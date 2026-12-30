// Inspect conventional Word comment and relationship parts without following links.
use super::*;
pub(super) fn inspect(path: &str, data: &[u8], doc: &mut Document) -> Result<()> {
    let comments = path == "word/comments.xml";
    if !comments && path != "word/_rels/document.xml.rels" {
        return Ok(());
    }
    ensure!(data.len() <= 8 * 1024 * 1024, "annotation part too large");
    let mut reader = Reader::from_reader(data);
    reader.expand_empty_elements(true);
    let mut buf = vec![];
    let mut comment = None;
    let mut text = String::new();
    let mut inside = false;
    loop {
        match reader.read_event(&mut buf)? {
            Event::Start(e) => {
                let attr = |key: &[u8]| -> Result<String> {
                    for a in e.attributes() {
                        let a = a?;
                        if a.key.rsplit(|c| *c == b':').next() == Some(key) {
                            return Ok(a.unescape_and_decode_value(&reader)?);
                        }
                    }
                    Ok(String::new())
                };
                match e.local_name() {
                    b"Relationship" if !comments && attr(b"Type")?.ends_with("/image") => {
                        doc.images.push(json!({"id":attr(b"Id")?,"target":attr(b"Target")?,"external":attr(b"TargetMode")?=="External"}));
                    }
                    b"comment" if comments => {
                        comment = Some((attr(b"id")?, attr(b"author")?, attr(b"date")?));
                        text.clear()
                    }
                    b"t" => inside = true,
                    b"p" if !text.is_empty() => text.push('\n'),
                    _ => {}
                }
            }
            Event::Text(t) if inside && comment.is_some() => {
                text.push_str(&t.unescape_and_decode(&reader)?)
            }
            Event::End(e) if e.local_name() == b"t" => inside = false,
            Event::End(e) if e.local_name() == b"comment" => {
                if let Some((id, author, date)) = comment.take() {
                    doc.comments
                        .push(json!({"id":id,"author":author,"date":date,"text":text}));
                }
            }
            Event::DocType(_) => bail!("unsupported annotation DTD"),
            Event::Eof => break,
            _ => {}
        }
        buf.clear()
    }
    Ok(())
}

pub(super) const RELS: &str = "word/_rels/document.xml.rels";

// Only URL attributes may differ. Keep IDs, other attributes, other
// relationships and the surrounding XML byte-identical. Never resolve URLs.
pub(super) fn links(data: &[u8]) -> Result<(Vec<u8>, Vec<String>)> {
    let mut reader = Reader::from_reader(data);
    let mut buf = vec![];
    let mut skeleton = Vec::new();
    let mut targets = vec![];
    let mut last = 0;
    loop {
        let pos = reader.buffer_position();
        match reader.read_event(&mut buf)? {
            Event::Empty(tag) if tag.local_name() == b"Relationship" => {
                let mut attrs = BTreeMap::new();
                for a in tag.attributes() {
                    let a = a?;
                    attrs.insert(a.key.to_vec(), a.unescape_and_decode_value(&reader)?);
                }
                let get = |key: &[u8]| attrs.get(key).map(String::as_str).unwrap_or("");
                if get(b"Type").ends_with("/hyperlink") && get(b"TargetMode") == "External" {
                    let dest = get(b"Target");
                    ensure!(
                        (dest.starts_with("https://") || dest.starts_with("http://"))
                            && !dest.chars().any(|c| c.is_control() || c.is_whitespace()),
                        "non-web target"
                    );
                    let end = reader.buffer_position();
                    let src = std::str::from_utf8(&data[pos..end])?;
                    let offset = src.find(" Target=\"").context("noncanonical target")? + 9;
                    let n = src[offset..]
                        .find('"')
                        .context("target missing closing quote")?;
                    skeleton.extend_from_slice(&data[last..pos + offset]);
                    skeleton.push(0);
                    last = pos + offset + n;
                    targets.push(format!("{} → {}", get(b"Id"), dest));
                }
            }
            Event::Eof => break,
            _ => {}
        }
        buf.clear()
    }
    skeleton.extend_from_slice(&data[last..]);
    Ok((skeleton, targets))
}
