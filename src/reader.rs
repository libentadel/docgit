// Reader-only data. Source bytes, merge eligibility and draft layout stay
// under the existing package parser and export checks.
use super::*;
use base64::{Engine, engine::general_purpose::STANDARD};

fn inline_image(bytes: &[u8], path: &str, budget: &mut usize) -> Option<String> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).ok()?;
    let entry = zip.by_name(path).ok()?;
    let cap = (*budget).min(4 * 1024 * 1024);
    if entry.size() > cap as u64 {
        return None;
    }
    let mut image = Vec::new();
    entry.take(cap as u64 + 1).read_to_end(&mut image).ok()?;
    if image.len() > cap {
        return None;
    }
    let format = if image.starts_with(b"\x89PNG\r\n\x1a\n") {
        "png"
    } else if image.starts_with(b"\xff\xd8\xff") {
        "jpeg"
    } else {
        return None;
    };
    *budget -= image.len();
    Some(format!(
        "data:image/{format};base64,{}",
        STANDARD.encode(image)
    ))
}

fn drawings(doc: &Document) -> Vec<(usize, String)> {
    let mut refs = HashMap::new();
    for image in &doc.images {
        if image["external"] == false {
            let target = image["target"].as_str().unwrap_or_default();
            let path = target
                .strip_prefix('/')
                .map(str::to_owned)
                .unwrap_or_else(|| format!("word/{target}"));
            if path.starts_with("word/media/") && doc.parts.contains_key(&path) {
                refs.insert(image["id"].as_str().unwrap_or_default(), path);
            }
        }
    }
    doc.drawings
        .iter()
        .take(128)
        .filter_map(|(position, id)| Some((*position, refs.get(id.as_str())?.clone())))
        .collect()
}

pub(super) fn context(inputs: &[Vec<u8>; 3], docs: [&Document; 3], report: &Value) -> Value {
    let base = docs[0];
    let mut budget = 8 * 1024 * 1024;
    let mut media = BTreeMap::new();
    let mut seen = BTreeSet::new();
    let mut include = |side: usize, path: &str| {
        if let Some(hash) = docs[side].parts.get(path)
            && seen.len() < 128
            && seen.insert(hash)
            && let Some(url) = inline_image(&inputs[side], path, &mut budget)
        {
            media.insert(hash, url);
        }
    };
    for change in report["image_changes"].as_array().unwrap().iter().take(32) {
        for side in 0..3 {
            include(side, change["image"].as_str().unwrap());
        }
    }
    let mut positions = vec![];
    let [a, b, c] = docs.map(drawings);
    // Avoid implying unchanged placement when a drawing or its anchor moved.
    if a == b && a == c && docs.iter().all(|d| d.lines.len() == base.lines.len()) {
        for (pos, path) in a {
            if docs
                .iter()
                .all(|d| d.parts.get(&path) == base.parts.get(&path))
            {
                include(0, &path);
                positions.push(json!({"paragraph":pos,"hash":base.parts[&path]}));
            }
        }
    }
    let mut headings = BTreeMap::new();
    for item in &base.formatting {
        if item["property"] == "pStyle"
            && let Some(style) = item["value"].as_str()
            && let Some(n) = item["paragraph"].as_u64()
            && let Ok(i) = base.body_positions.binary_search(&(n as usize))
        {
            match style.to_ascii_lowercase().as_str() {
                "title" => {
                    headings.insert(i, "title");
                }
                "heading1" | "heading2" | "heading3" => {
                    headings.insert(i, "heading");
                }
                _ => {}
            }
        }
    }
    json!({"body":base.lines,"tables":base.tables,"table_after":base.table_after,
        "headings":headings,"drawings":positions,"media":media})
}
