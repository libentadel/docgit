#[path = "align.rs"]
mod align;
#[path = "annotations.rs"]
mod annotations;
#[path = "draft.rs"]
mod draft;
#[path = "reader.rs"]
mod reader;
use anyhow::{Context, Result, bail, ensure};
use quick_xml::{Reader, events::Event};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    io::{Cursor, Read},
};

#[derive(Default)]
struct Document {
    has_body: bool,
    lines: Vec<String>,
    body_positions: Vec<usize>,
    table_after: Vec<usize>,
    drawings: Vec<(usize, String)>,
    tables: Vec<Vec<Vec<Vec<String>>>>,
    complex: bool,
    grid: Vec<Value>,
    comments: Vec<Value>,
    images: Vec<Value>,
    links: Option<(Vec<u8>, Vec<String>)>,
    anchors: Vec<Value>,
    formatting: Vec<Value>,
    tracked: Vec<Value>,
    parts: BTreeMap<String, String>,
}

// Reuse a validated media digest only within one review, after comparing
// the complete compressed bytes and the corresponding ZIP entry metadata.
type MediaCache<'a> = HashMap<String, (&'a [u8], zip::CompressionMethod, u32, u64, String)>;
fn parse<'a>(bytes: &'a [u8], cache: &mut MediaCache<'a>) -> Result<Document> {
    let mut doc = Document::default();
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes))?;
    ensure!(zip.len() <= 4096, "too many package entries");
    let mut remaining: u64 = 64 * 1024 * 1024;
    for i in 0..zip.len() {
        let entry = zip.by_index(i)?;
        let name = entry.name().to_owned();
        ensure!(
            entry.enclosed_name().is_some() && !doc.parts.contains_key(&name),
            "unsafe or repeated part"
        );
        let media = if name.starts_with("word/media/") && entry.compressed_size() >= 4096 {
            let start = entry.data_start() as usize;
            let raw = bytes
                .get(start..start.saturating_add(entry.compressed_size() as usize))
                .context("invalid media range")?;
            if let Some((old, method, crc, size, hash)) = cache.get(&name)
                && entry.compression() == *method
                && entry.crc32() == *crc
                && entry.size() == *size
                && *raw == **old
            {
                remaining = remaining
                    .checked_sub(*size)
                    .context("expanded package exceeds review limits")?;
                doc.parts.insert(name, hash.clone());
                continue;
            }
            Some((raw, entry.compression(), entry.crc32(), entry.size()))
        } else {
            None
        };
        let mut data = Vec::new();
        let main = name == "word/document.xml";
        let limit = if main {
            remaining.min(8 * 1024 * 1024)
        } else {
            remaining
        };
        entry.take(limit + 1).read_to_end(&mut data)?;
        ensure!(
            data.len() as u64 <= limit,
            "expanded package exceeds review limits"
        );
        remaining -= data.len() as u64;
        annotations::inspect(&name, &data, &mut doc)?;
        if name == annotations::RELS {
            doc.links = annotations::links(&data).ok();
        }
        let hash = super::digest(&data);
        if let Some((raw, method, crc, size)) = media {
            ensure!(data.len() as u64 == size, "media size mismatch");
            cache.insert(name.clone(), (raw, method, crc, size, hash.clone()));
        }
        doc.parts.insert(name, hash);
        if main {
            read_body(&data, &mut doc)?;
        }
    }
    ensure!(doc.has_body, "missing Word document body");
    Ok(doc)
}

fn read_body(xml: &[u8], doc: &mut Document) -> Result<()> {
    let mut r = Reader::from_reader(xml);
    r.expand_empty_elements(true);
    let (mut buf, mut nsbuf) = (vec![], vec![]);
    let mut stack: Vec<Vec<u8>> = vec![];
    let (mut body, mut paragraph) = (false, false);
    let (mut depth, mut number, mut deleted) = (0usize, 0usize, 0usize);
    let mut line = String::new();
    let mut props = vec![];
    let mut start = 0;
    let mut revisions: Vec<(String, String, String)> = vec![];
    loop {
        let (ns, event) = r.read_namespaced_event(&mut buf, &mut nsbuf)?;
        let word =
            ns == Some(b"http://schemas.openxmlformats.org/wordprocessingml/2006/main".as_slice());
        match event {
            Event::Start(e) => {
                ensure!(stack.len() < 128, "XML nested too deeply");
                let tag = if word { e.local_name() } else { b"other" };
                let attr = |key: &[u8]| -> Result<String> {
                    for a in e.attributes() {
                        let a = a?;
                        if a.key.rsplit(|c| *c == b':').next() == Some(key) {
                            return Ok(a.unescape_and_decode_value(&r)?);
                        }
                    }
                    Ok(String::new())
                };
                if paragraph
                    && depth == 0
                    && ns
                        == Some(b"http://schemas.openxmlformats.org/drawingml/2006/main".as_slice())
                    && e.local_name() == b"blip"
                {
                    let rid = attr(b"embed")?;
                    if !rid.is_empty() {
                        doc.drawings.push((doc.lines.len(), rid));
                    }
                }
                match tag{
b"body"=>{doc.has_body=true;body=true},
b"tbl" if body=>{depth+=1;if depth==1{doc.table_after.push(doc.lines.len());doc.tables.push(vec![])}else{doc.complex=true}},
b"tr" if depth==1=>doc.tables.last_mut().unwrap().push(vec![]),
b"tc" if depth==1=>doc.tables.last_mut().unwrap().last_mut().context("cell outside row")?.push(vec![]),
b"gridSpan"|b"vMerge"|b"hMerge" if depth==1=>{
let t=doc.tables.last().context("missing table")?;
doc.grid.push(json!([doc.tables.len(),t.len(),t.last().map(Vec::len),String::from_utf8_lossy(tag),attr(b"val")?]));
},
b"gridBefore"|b"gridAfter"=>doc.complex=true,
b"commentReference" if paragraph=>doc.anchors.push(json!({"paragraph":number,"comment":attr(b"id")?})),
b"p" if body=>{ensure!(!paragraph&&number<50000,"nested or excessive paragraphs");paragraph=true;number+=1;line.clear()},
b"r"=>{start=line.len();props.clear()},
b"tab" if paragraph&&deleted==0=>line.push('\t'),
b"br"|b"cr" if paragraph&&deleted==0=>line.push('\n'),
b"ins"|b"del"|b"moveFrom"|b"moveTo"=>{
if matches!(tag,b"del"|b"moveFrom"){deleted+=1}
revisions.push((String::from_utf8(tag.to_vec())?,attr(b"author")?,String::new()));
},
b"pStyle"|b"jc" if paragraph=>doc.formatting.push(json!({"paragraph":number,"property":String::from_utf8_lossy(tag),"value":attr(b"val")?})),
b"b"|b"i"|b"u"|b"highlight"|b"color"|b"sz"|b"rStyle"|b"strike" if paragraph && stack.last().map(Vec::as_slice)==Some(b"rPr")=>{
props.push(json!([String::from_utf8_lossy(tag),attr(b"val")?]));
},
_=>{}
}
                stack.push(tag.to_vec());
            }
            Event::Text(t)
                if matches!(stack.last().map(Vec::as_slice), Some(b"t" | b"delText")) =>
            {
                let text = t.unescape_and_decode(&r)?;
                if let Some((_, _, s)) = revisions.last_mut() {
                    s.push_str(&text)
                }
                if paragraph && deleted == 0 && stack.last().unwrap() == b"t" {
                    line.push_str(&text)
                }
            }
            Event::End(_) => match stack.pop().as_deref() {
                Some(b"r") if !props.is_empty() && line.len() > start => {
                    doc.formatting.push(json!({"paragraph":number,"utf8_bytes":[start,line.len()],"properties":props}));
                    props.clear()
                }
                Some(b"ins" | b"del" | b"moveFrom" | b"moveTo") => {
                    let (kind, author, text) = revisions.pop().context("invalid revision")?;
                    if kind == "del" || kind == "moveFrom" {
                        deleted -= 1
                    }
                    doc.tracked
                        .push(json!({"type":kind,"author":author,"text":text,"paragraph":number}));
                }
                Some(b"p") if paragraph => {
                    paragraph = false;
                    let text = std::mem::take(&mut line);
                    if depth == 0 {
                        doc.body_positions.push(number);
                        doc.lines.push(text)
                    } else {
                        doc.tables
                            .last_mut()
                            .and_then(|t| t.last_mut())
                            .and_then(|row| row.last_mut())
                            .context("paragraph outside table cell")?
                            .push(text)
                    }
                }
                Some(b"tbl") if depth > 0 => depth -= 1,
                Some(b"body") => body = false,
                _ => {}
            },
            Event::DocType(_) => bail!("DTDs unsupported"),
            Event::Eof => break,
            _ => {}
        }
        buf.clear();
    }
    ensure!(stack.is_empty(), "incomplete XML");
    Ok(())
}

fn kind<T: PartialEq>(a: T, u: T, v: T) -> &'static str {
    if u == v {
        "both"
    } else if u == a {
        "right"
    } else if v == a {
        "left"
    } else {
        "conflict"
    }
}
fn structure(docs: [&Document; 3]) -> Vec<Value> {
    let mut out = vec![];
    let shapes = docs.map(|d| {
        d.tables
            .iter()
            .map(|t| t.iter().map(Vec::len).collect::<Vec<_>>())
            .collect::<Vec<_>>()
    });
    if docs.iter().any(|d| d.complex || d.grid != docs[0].grid)
        || shapes[0] != shapes[1]
        || shapes[0] != shapes[2]
    {
        out.push(json!({"kind":"manual_review","reason":"Different table dimensions or complex cells. Coordinate matching disabled.","dimensions":shapes,"tables":docs.map(|d|&d.tables)}));
        return out;
    }
    for (t, table) in docs[0].tables.iter().enumerate() {
        for (i, row) in table.iter().enumerate() {
            for (j, a) in row.iter().enumerate() {
                let [_, u, v] = docs.map(|d| &d.tables[t][i][j]);
                if a != u || a != v {
                    out.push(json!({"table":t+1,"row":i+1,"column":j+1,"kind":kind(a,u,v),"base":a,"left":u,"right":v}))
                }
            }
        }
    }
    out
}
// Only anchor paragraphs unique in all three copies, in consistent order.
fn index(lines: &[String]) -> HashMap<&str, Option<usize>> {
    let mut map = HashMap::new();
    for (i, s) in lines.iter().enumerate() {
        map.entry(s.as_str())
            .and_modify(|x| *x = None)
            .or_insert(Some(i));
    }
    map
}
pub fn compare([base, left, right]: [Vec<u8>; 3]) -> Result<Value> {
    analyze(&[base, left, right])
}
pub(crate) fn analyze(inputs: &[Vec<u8>; 3]) -> Result<Value> {
    analyze_with_context(inputs, false)
}

// Only the interactive workspace needs the unchanged text. Keep ordinary
// reports small and avoid disclosing additional text in shared JSON.
pub(crate) fn analyze_with_context(inputs: &[Vec<u8>; 3], context: bool) -> Result<Value> {
    let [base, left, right] = inputs;
    let mut cache = MediaCache::new();
    let docs = [
        parse(base, &mut cache)?,
        parse(left, &mut cache)?,
        parse(right, &mut cache)?,
    ];
    let refs = docs.each_ref();
    let [b, l, r] = refs.map(|d| &d.lines);
    let (mut changes, moves) = align::compare([b, l, r]);
    align::link_moves(&mut changes);
    let mut tables = structure(refs);
    for cell in &mut tables {
        if cell["kind"] != "manual_review" {
            align::annotate(cell)
        }
    }
    let mut parts = vec![];
    for path in docs
        .iter()
        .flat_map(|d| d.parts.keys())
        .collect::<BTreeSet<_>>()
    {
        let [a, u, v] = refs.map(|d| d.parts.get(path));
        if a != u || a != v {
            parts.push(json!({"path":path,"category":if path.starts_with("word/media/"){"media"}else{"package"},"side":if a==u {"right"} else if a==v {"left"} else if u==v {"both_identical"} else {"both_different"},"base":a,"left":u,"right":v}));
        }
    }
    let [a, u, v] = refs.map(|d| &d.formatting);
    let formatting = (a != u || a != v).then(|| json!({"base":a,"left":u,"right":v}));
    let [x, y, z] = refs.map(|d| &d.tracked);
    let mut report = json!({"warning":"Partial review. Table positions assume stable ordering. Formatting snapshots use document paragraph numbers. Media and package hashes compare bytes only. Selections include whole paragraph formatting. Drafts retain base metadata. Layout and other parts require manual inspection.","changes":changes,"possible_moves":moves,"table_changes":tables,"formatting":formatting,"tracked_changes":{"base":x,"left":y,"right":z},"changed_parts":parts});
    for (k, d) in ["base", "left", "right"].into_iter().zip(refs) {
        report["annotations"][k] = json!({"comments":d.comments,"anchors":d.anchors,"images":d.images,"merged_cells":d.grid});
    }
    report["style_changes"] = Value::Array(style_choices(refs));
    let mut images = vec![];
    for p in report["changed_parts"].as_array().unwrap() {
        let path = p["path"].as_str().unwrap();
        if p["category"] == "media"
            && ["base", "left", "right"].iter().all(|k| p[*k].is_string())
            && matches!(
                path.rsplit('.')
                    .next()
                    .unwrap_or("")
                    .to_ascii_lowercase()
                    .as_str(),
                "jpg" | "jpeg" | "png"
            )
            && base_image_target(refs[0], path)
        {
            images.push(json!({"image":path,"kind":kind(&p["base"],&p["left"],&p["right"]),"base":[p["base"]],"left":[p["left"]],"right":[p["right"]]}));
        }
    }
    report["image_changes"] = Value::Array(images);
    report["link_changes"] = json!([]);
    if let [Some((sa, a)), Some((su, u)), Some((sv, v))] = refs.map(|d| d.links.as_ref())
        && sa == su
        && sa == sv
        && (a != u || a != v)
    {
        report["link_changes"] =
            json!([{"links":annotations::RELS,"kind":kind(a,u,v),"base":a,"left":u,"right":v}]);
    }
    report["draft_blocked"] = draft::eligibility(inputs, &report);
    draft::suggest(inputs, &mut report)?;
    if context {
        report["context"] = reader::context(inputs, refs, &report);
        for change in report["changes"].as_array_mut().unwrap() {
            if let (Some(before), Some(after)) =
                (change["base"][0].as_str(), change["combined"][0].as_str())
            {
                let runs = align::words(before, after);
                if !runs.is_null() {
                    change["words"]["combined"] = runs;
                }
            }
        }
    }
    report["review_id"] = json!(crate::digest(
        format!("v11{:?}", inputs.each_ref().map(|b| crate::digest(b))).as_bytes()
    ));
    Ok(report)
}
pub(crate) fn export(inputs: &[Vec<u8>; 3], choices: &Value) -> Result<Vec<u8>> {
    let report = analyze(inputs)?;
    draft::export(inputs, &report, choices)
}
// Keep formatting-only decisions separate so paragraph text diff consumers
// do not misinterpret a highlight or bold change as a rewrite.
fn style_choices(docs: [&Document; 3]) -> Vec<Value> {
    let [base, left, right] = docs;
    if docs
        .iter()
        .any(|d| d.lines.len() != base.lines.len() || d.body_positions != base.body_positions)
    {
        return vec![];
    }
    let by_position = docs.map(|d| {
        let mut result = BTreeMap::<usize, Vec<&Value>>::new();
        for item in &d.formatting {
            let n = item["paragraph"].as_u64().unwrap() as usize;
            result.entry(n).or_default().push(item);
        }
        result
    });
    let unique = index(&base.lines);
    let mut rows = vec![];
    for (i, n) in base.body_positions.iter().enumerate() {
        let text = &base.lines[i];
        if text != &left.lines[i] || text != &right.lines[i] {
            continue;
        }
        let [a, u, v] = by_position
            .each_ref()
            .map(|m| m.get(n).map(Vec::as_slice).unwrap_or_default());
        if a == u && a == v {
            continue;
        }
        let label = if unique[text.as_str()].is_none() {
            "ambiguous"
        } else {
            kind(a, u, v)
        };
        rows.push(
            json!({"base_start":i+1,"kind":label,"base":[text],"left":[text],"right":[text],
            "styles":{"base":a,"left":u,"right":v}}),
        );
    }
    rows
}
fn base_image_target(doc: &Document, path: &str) -> bool {
    doc.images.iter().any(|i| {
        i["external"] == false
            && i["target"].as_str().is_some_and(|t| {
                t == path.trim_start_matches("word/") || t.strip_prefix('/') == Some(path)
            })
    })
}
