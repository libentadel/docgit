// Structural edits use whole runs of adjacent body paragraphs. The three
// cursors advance independently, so a left insertion never shifts right edits.
use super::*;
pub(super) fn needed(report: &Value) -> bool {
    report["possible_moves"] != json!([])
        || report["changes"].as_array().unwrap().iter().any(|c| {
            ["base", "left", "right"]
                .iter()
                .any(|s| c[*s].as_array().unwrap().len() != 1)
        })
}
fn block(l: &Layout, i: usize) -> &[u8] {
    &l.xml[l.spans[i].range.clone()]
}
pub(super) fn build(
    layouts: &[Layout; 3],
    report: &Value,
    choices: Option<&[Value]>,
) -> Result<(Vec<u8>, Vec<String>)> {
    let base = &layouts[0];
    ensure!(
        report["table_changes"] == json!([]) && report["style_changes"] == json!([]),
        "separate structural and style changes first"
    );
    for l in layouts {
        ensure!(
            !l.spans.is_empty()
                && l.spans
                    .iter()
                    .all(|p| p.simple && matches!(p.location, Location::Body(_))),
            "requires ordinary body paragraphs"
        );
        ensure!(
            l.spans
                .windows(2)
                .all(|pair| pair[0].range.end == pair[1].range.start),
            "interleaved content or whitespace"
        );
        ensure!(
            l.xml[..l.spans[0].range.start] == base.xml[..base.spans[0].range.start]
                && l.xml[l.spans.last().unwrap().range.end..]
                    == base.xml[base.spans.last().unwrap().range.end..],
            "body wrapper or section changed"
        );
    }
    let mut xml = base.xml[..base.spans[0].range.start].to_vec();
    let mut cursor = [0usize; 3];
    let mut expected = vec![];
    let mut move_sides = BTreeMap::new();
    let names = ["base", "left", "right"];
    let docs = layouts.each_ref().map(|l| {
        let mut d = Document::default();
        read_body(&l.xml, &mut d).map(|_| d.lines)
    });
    let [b, l, r] = docs;
    let lines = [b?, l?, r?];
    for (i, c) in rows(report).enumerate() {
        ensure!(
            c["kind"] != "ambiguous",
            "repeated paragraph requires manual alignment"
        );
        let at = c["base_start"].as_u64().unwrap() as usize - 1;
        ensure!(at >= cursor[0], "overlapping changes");
        while cursor[0] < at {
            copy_common(layouts, &lines, &mut cursor, &mut xml, &mut expected)?;
        }
        let side = if let Some(picks) = choices {
            names
                .iter()
                .position(|s| picks[i] == *s)
                .context("choose base, left or right")?
        } else {
            0
        };
        if let Some(group) = c["move_group"].as_u64() {
            ensure!(
                *move_sides.entry(group).or_insert(side) == side,
                "choose the same side for both ends of a move"
            );
        }
        for j in 0..3 {
            let values = c[names[j]].as_array().unwrap();
            for text in values {
                let n = cursor[j];
                ensure!(
                    lines[j].get(n).is_some_and(|s| text == s) && n < layouts[j].spans.len(),
                    "paragraph alignment mismatch"
                );
                if j == side {
                    xml.extend_from_slice(block(&layouts[j], n));
                    expected.push(lines[j][n].clone())
                }
                cursor[j] += 1;
            }
        }
    }
    while cursor[0] < base.spans.len() {
        copy_common(layouts, &lines, &mut cursor, &mut xml, &mut expected)?;
    }
    ensure!(
        !expected.is_empty()
            && (0..3).all(|j| cursor[j] == layouts[j].spans.len() && cursor[j] == lines[j].len()),
        "empty draft or unaccounted paragraphs"
    );
    xml.extend_from_slice(&base.xml[base.spans.last().unwrap().range.end..]);
    Ok((xml, expected))
}
fn copy_common(
    layouts: &[Layout; 3],
    lines: &[Vec<String>; 3],
    cursor: &mut [usize; 3],
    xml: &mut Vec<u8>,
    expected: &mut Vec<String>,
) -> Result<()> {
    ensure!(
        (0..3).all(|j| cursor[j] < layouts[j].spans.len() && cursor[j] < lines[j].len()),
        "missing common paragraph"
    );
    let raw = block(&layouts[0], cursor[0]);
    ensure!(
        (1..3).all(|j| block(&layouts[j], cursor[j]) == raw),
        "unreviewed formatting or hidden changes"
    );
    xml.extend_from_slice(raw);
    expected.push(lines[0][cursor[0]].clone());
    for n in cursor {
        *n += 1
    }
    Ok(())
}
