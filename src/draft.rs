#[path = "structural.rs"]
mod structural;
// Replace complete reviewed paragraph spans. Bytes outside them belong to the base.
use super::*;
use std::{io::Write, ops::Range};
use zip::{ZipArchive, ZipWriter, write::FileOptions};
const MAIN: &str = "word/document.xml";

#[derive(Clone, Copy, PartialEq, Eq, Ord, PartialOrd, Debug)]
enum Location {
    Body(usize),
    Cell(usize, usize, usize),
}
struct Span {
    range: Range<usize>,
    location: Location,
    simple: bool,
}
struct Layout {
    xml: Vec<u8>,
    spans: Vec<Span>,
    skeleton: Vec<u8>,
}

fn layout(bytes: &[u8]) -> Result<Layout> {
    let mut zip = ZipArchive::new(Cursor::new(bytes))?;
    ensure!(
        !zip.file_names().any(|p| {
            let s = p.to_ascii_lowercase();
            s.contains("signature") || s.contains("vbaproject")
        }),
        "signed or macro package"
    );
    let mut xml = vec![];
    zip.by_name(MAIN)?.take(8388609).read_to_end(&mut xml)?;
    let mut reader = Reader::from_reader(xml.as_slice());
    reader.expand_empty_elements(true);
    let mut buf = vec![];
    let mut spans = vec![];
    let mut start = None;
    let mut simple = true;
    let (mut table, mut row, mut col, mut para) = (0, 0, 0, 0);
    let mut in_table = false;
    let mut skeleton = vec![];
    let mut last = 0;
    loop {
        let pos = reader.buffer_position();
        match reader.read_event(&mut buf)? {
            Event::Start(e) => match e.name() {
                b"w:tbl" => {
                    ensure!(!in_table, "nested table");
                    in_table = true;
                    table += 1;
                    row = 0
                }
                b"w:tr" => {
                    row += 1;
                    col = 0
                }
                b"w:tc" => col += 1,
                b"w:p" => {
                    ensure!(start.is_none(), "nested paragraph");
                    start = Some(pos);
                    simple = true
                }
                b"w:ins" | b"w:del" | b"w:moveFrom" | b"w:moveTo" if start.is_some() => {
                    simple = false
                }
                b"w:ins" | b"w:del" | b"w:moveFrom" | b"w:moveTo" | b"w:fldChar"
                | b"w:fldSimple" | b"w:sdt" => {
                    bail!("tracked revisions, fields or controls require manual review")
                }
                b"w:t"
                | b"w:r"
                | b"w:pPr"
                | b"w:rPr"
                | b"w:pStyle"
                | b"w:jc"
                | b"w:spacing"
                | b"w:ind"
                | b"w:keepNext"
                | b"w:keepLines"
                | b"w:widowControl"
                | b"w:tab"
                | b"w:br"
                | b"w:cr"
                | b"w:b"
                | b"w:i"
                | b"w:u"
                | b"w:bCs"
                | b"w:iCs"
                | b"w:color"
                | b"w:highlight"
                | b"w:sz"
                | b"w:szCs"
                | b"w:kern"
                | b"w:rStyle"
                | b"w:rFonts"
                | b"w:lang"
                | b"w:strike"
                | b"w:vertAlign"
                | b"w:rtl"
                | b"w:shd"
                | b"w:contextualSpacing"
                | b"w:jcCs" => {}
                _ => simple = false,
            },
            Event::End(e) if e.name() == b"w:tbl" => in_table = false,
            Event::End(e) if e.name() == b"w:p" => {
                let begin = start.take().context("invalid paragraph")?;
                let end = reader.buffer_position();
                ensure!(xml[begin..end].starts_with(b"<w:p"), "unexpected XML span");
                skeleton.extend_from_slice(&xml[last..begin]);
                skeleton.push(0);
                last = end;
                let location = if in_table {
                    Location::Cell(table, row, col)
                } else {
                    para += 1;
                    Location::Body(para)
                };
                spans.push(Span {
                    location,
                    range: begin..end,
                    simple,
                });
            }
            Event::Eof => break,
            Event::Text(_) | Event::Decl(_) | Event::End(_) | Event::Comment(_) => {}
            _ => bail!("unsupported XML for export"),
        }
        buf.clear();
    }
    skeleton.extend_from_slice(&xml[last..]);
    Ok(Layout {
        xml,
        spans,
        skeleton,
    })
}

fn location(row: &Value) -> Location {
    let n = |key: &str| row[key].as_u64().unwrap_or(0) as usize;
    if row["table"].is_number() {
        Location::Cell(n("table"), n("row"), n("column"))
    } else {
        Location::Body(n("base_start"))
    }
}
fn rows(report: &Value) -> impl Iterator<Item = &Value> {
    ["changes", "table_changes", "style_changes"]
        .into_iter()
        .flat_map(|k| report[k].as_array().unwrap())
}

fn layouts(inputs: &[Vec<u8>; 3], report: &Value) -> Result<[Layout; 3]> {
    ensure!(
        report["changed_parts"]
            .as_array()
            .unwrap()
            .iter()
            .all(|p| matches!(
                p["path"].as_str(),
                Some(MAIN | "docProps/core.xml" | "docProps/app.xml")
            ) || (p["path"] == annotations::RELS
                && report["link_changes"][0].is_object())
                || report["image_changes"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|c| c["image"] == p["path"])),
        "non-metadata package parts changed"
    );
    let [a, b, c] = inputs;
    let layouts = [layout(a)?, layout(b)?, layout(c)?];
    if structural::needed(report) {
        structural::build(&layouts, report, None)?;
        return Ok(layouts);
    }
    let mut reviewed = BTreeMap::new();
    for change in rows(report) {
        ensure!(
            change["kind"] != "manual_review" && change["kind"] != "ambiguous",
            "ambiguous or complex structure"
        );
        let count = change["base"].as_array().unwrap().len();
        ensure!(
            count > 0
                && (change["table"].is_number() || count == 1)
                && ["left", "right"]
                    .iter()
                    .all(|k| change[*k].as_array().unwrap().len() == count),
            "insertion, deletion or grouped replacement"
        );
        reviewed.insert(location(change), count);
    }

    let base = &layouts[0];
    ensure!(
        layouts
            .iter()
            .all(|l| l.skeleton == base.skeleton && l.spans.len() == base.spans.len()),
        "document or table structure changed"
    );
    for (i, span) in base.spans.iter().enumerate() {
        let active = reviewed.get_mut(&span.location);
        for l in &layouts {
            let other = &l.spans[i];
            ensure!(other.location == span.location, "paragraph mapping changed");
            if l.xml[other.range.clone()] != base.xml[span.range.clone()] {
                ensure!(active.is_some(), "unreviewed paragraph markup changed");
                ensure!(
                    (span.simple && other.simple)
                        || same_protected_markup(
                            &base.xml[span.range.clone()],
                            &l.xml[other.range.clone()]
                        )?,
                    "edited paragraph contains protected markup (drawing, link, bookmark or unsupported property)"
                );
            }
        }
        if let Some(n) = active {
            *n = n.checked_sub(1).context("paragraph mismatch")?
        }
    }
    ensure!(
        reviewed.values().all(|n| *n == 0),
        "incomplete paragraph mapping"
    );
    Ok(layouts)
}
pub(super) fn eligibility(inputs: &[Vec<u8>; 3], report: &Value) -> Value {
    match layouts(inputs, report) {
        Ok(_) => Value::Null,
        Err(e) => json!(e.to_string()),
    }
}
pub fn export(inputs: &[Vec<u8>; 3], report: &Value, choices: &Value) -> Result<Vec<u8>> {
    ensure!(
        choices["review_id"] == report["review_id"],
        "decisions belong to another review"
    );
    let layouts = layouts(inputs, report)?;
    let base = &layouts[0];
    let mut expected = parse(&inputs[0], &mut MediaCache::new())?;
    let rows: Vec<_> = rows(report).collect();
    let selected = choices["choices"].as_array().context("missing choices")?;
    let part_rows: Vec<_> = ["image_changes", "link_changes"]
        .iter()
        .flat_map(|k| report[*k].as_array().unwrap())
        .collect();
    ensure!(
        selected.len() == rows.len() + part_rows.len(),
        "choose every change"
    );
    let (selected, picks) = selected.split_at(rows.len());
    let mut images = BTreeMap::new();
    for (row, pick) in part_rows.into_iter().zip(picks) {
        let side = match pick.as_str() {
            Some("base") => 0,
            Some("left") => 1,
            Some("right") => 2,
            _ => bail!("invalid part choice"),
        };
        let name = row["image"].as_str().or(row["links"].as_str()).unwrap();
        let part = report["changed_parts"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["path"] == name)
            .context("missing package part")?;
        expected.parts.insert(
            name.to_string(),
            part[pick.as_str().unwrap()].as_str().unwrap().to_string(),
        );
        images.insert(name, side);
    }
    if structural::needed(report) {
        let (xml, lines) = structural::build(&layouts, report, Some(selected))?;
        expected.lines = lines;
        return package(inputs, xml, expected, &images);
    }
    let mut combined = BTreeMap::new();
    let mut sources = BTreeMap::new();
    for (row, choice) in rows.iter().zip(selected) {
        let side = choice.as_str().context("unresolved decision")?;
        let loc = location(row);
        sources.insert(
            loc,
            match side {
                "base" => 0,
                "left" => 1,
                "right" => 2,
                "combined" if row["combined"][0].is_string() => {
                    combined.insert(loc, row["combined"][0].as_str().unwrap());
                    0
                }
                _ => bail!("invalid choice"),
            },
        );
        let values: Vec<String> = serde_json::from_value(row[side].clone())?;
        match loc {
            Location::Body(n) => expected.lines[n - 1] = values[0].clone(),
            Location::Cell(t, r, c) => expected.tables[t - 1][r - 1][c - 1] = values,
        }
    }
    let mut xml = vec![];
    let mut last = 0;
    for (i, span) in base.spans.iter().enumerate() {
        xml.extend_from_slice(&base.xml[last..span.range.start]);
        let src = &layouts[*sources.get(&span.location).unwrap_or(&0)];
        let block = &src.xml[src.spans[i].range.clone()];
        if let Some(text) = combined.get(&span.location) {
            let (prefix, suffix) = plain_span(block).context("unsupported combined run")?;
            let text = quick_xml::escape::escape(text.as_bytes());
            xml.extend_from_slice(prefix.as_bytes());
            xml.extend_from_slice(b"<w:t>");
            xml.extend_from_slice(&text);
            xml.extend_from_slice(b"</w:t>");
            xml.extend_from_slice(suffix.as_bytes());
        } else {
            xml.extend_from_slice(block)
        }
        last = span.range.end;
    }
    xml.extend_from_slice(&base.xml[last..]);
    package(inputs, xml, expected, &images)
}
fn package(
    inputs: &[Vec<u8>; 3],
    xml: Vec<u8>,
    mut expected: Document,
    images: &BTreeMap<&str, usize>,
) -> Result<Vec<u8>> {
    // Mixed returns can introduce colliding Word paragraph identities.
    ensure!(
        xml.len() <= 8 * 1024 * 1024,
        "generated XML exceeds review limit"
    );
    let mut reader = Reader::from_reader(xml.as_slice());
    let mut buf = vec![];
    let mut ids = BTreeSet::new();
    loop {
        match reader.read_event(&mut buf)? {
            Event::Start(e) | Event::Empty(e) if e.name() == b"w:p" => {
                for attr in e.attributes() {
                    let attr = attr?;
                    if attr.key.ends_with(b":paraId") {
                        ensure!(
                            ids.insert(
                                attr.unescape_and_decode_value(&reader)?
                                    .to_ascii_uppercase()
                            ),
                            "duplicate paragraph ID in selected draft"
                        );
                    }
                }
            }
            Event::Eof => break,
            _ => {}
        }
        buf.clear();
    }
    let mut zip = ZipArchive::new(Cursor::new(&inputs[0]))?;
    let mut sides = [
        ZipArchive::new(Cursor::new(&inputs[1]))?,
        ZipArchive::new(Cursor::new(&inputs[2]))?,
    ];
    let mut writer = ZipWriter::new(Cursor::new(vec![]));
    for i in 0..zip.len() {
        let entry = zip.by_index(i)?;
        if entry.name() == MAIN {
            writer.start_file(MAIN, FileOptions::default())?;
            writer.write_all(&xml)?;
        } else if let Some(side) = images.get(entry.name()).copied().filter(|s| *s > 0) {
            writer.raw_copy_file(sides[side - 1].by_name(entry.name())?)?;
        } else {
            writer.raw_copy_file(entry)?
        }
    }
    let bytes = writer.finish()?.into_inner();
    let actual = parse(&bytes, &mut MediaCache::new())?;
    expected.parts.insert(MAIN.into(), crate::digest(&xml));
    ensure!(
        actual.lines == expected.lines
            && actual.tables == expected.tables
            && actual.parts == expected.parts,
        "draft verification failed"
    );
    Ok(bytes)
}

// Combined text is available only for identically styled, single-run XML.
// Require exact prefix and suffix equality so no property changes disappear.
fn plain_span(block: &[u8]) -> Option<(&str, &str)> {
    let s = std::str::from_utf8(block).ok()?;
    let (before, rest) = s.split_once("<w:t>")?;
    let (_, after) = rest.split_once("</w:t>")?;
    if s.matches("<w:t").count() != 1
        || s.contains("<w:br")
        || s.contains("<w:cr")
        || s.contains("<w:tab")
    {
        return None;
    }
    Some((before, after))
}
pub(super) fn suggest(inputs: &[Vec<u8>; 3], report: &mut Value) -> Result<()> {
    if structural::needed(report) || !report["draft_blocked"].is_null() {
        return Ok(());
    }
    let rows = report["changes"].as_array_mut().unwrap();
    if !rows.iter().any(|c| c["kind"] == "conflict") {
        return Ok(());
    }
    let layouts = [
        layout(&inputs[0])?,
        layout(&inputs[1])?,
        layout(&inputs[2])?,
    ];
    for (i, span) in layouts[0].spans.iter().enumerate() {
        let Location::Body(n) = span.location else {
            continue;
        };
        let Ok(idx) = rows.binary_search_by_key(&n, |r| r["base_start"].as_u64().unwrap() as usize)
        else {
            continue;
        };
        let c = &mut rows[idx];
        if c["kind"] != "conflict" {
            continue;
        }
        let [a, u, v] = layouts
            .each_ref()
            .map(|l| plain_span(&l.xml[l.spans[i].range.clone()]));
        if a.is_none() || a != u || a != v {
            continue;
        }
        if let Some(text) = align::combine(
            c["base"][0].as_str().unwrap(),
            c["left"][0].as_str().unwrap(),
            c["right"][0].as_str().unwrap(),
        ) && text.trim() == text
            && !text.is_empty()
        {
            c["combined"] = json!([text])
        }
    }
    Ok(())
}

// A paragraph may contain a bookmark, drawing or section properties beside
// editable text. Mask only direct p/r/t text, never descendants of a link,
// tracked revision or field. All other bytes must be identical.
fn same_protected_markup(a: &[u8], b: &[u8]) -> Result<bool> {
    fn mask(bytes: &[u8]) -> Result<Vec<u8>> {
        let mut reader = Reader::from_reader(bytes);
        let mut buf = vec![];
        let mut stack = Vec::new();
        let mut result = vec![];
        let mut last = 0;
        loop {
            let at = reader.buffer_position();
            match reader.read_event(&mut buf)? {
                Event::Start(e) => stack.push(e.name().to_vec()),
                Event::End(_) => {
                    stack.pop();
                }
                Event::Text(t)
                    if stack.len() == 3
                        && stack[0] == b"w:p"
                        && stack[1] == b"w:r"
                        && stack[2] == b"w:t" =>
                {
                    let end = at + t.len();
                    ensure!(bytes.get(at..end) == Some(t.as_ref()), "invalid run range");
                    result.extend_from_slice(&bytes[last..at]);
                    result.push(0);
                    last = end;
                }
                Event::Eof => break,
                _ => {}
            }
            buf.clear()
        }
        result.extend_from_slice(&bytes[last..]);
        Ok(result)
    }
    Ok(mask(a)? == mask(b)?)
}
