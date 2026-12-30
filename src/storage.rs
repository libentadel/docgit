// Split at compressed ZIP payload boundaries, retaining headers, gaps, the
// central directory and trailing bytes. Restoration never re-encodes a ZIP.
use super::*;
use flate2::{Compression, read::ZlibDecoder, write::ZlibEncoder};
use std::io::Cursor;

fn boundaries(bytes: &[u8]) -> Vec<usize> {
    let mut points = vec![0, bytes.len()];
    if bytes.starts_with(b"PK")
        && let Ok(mut zip) = zip::ZipArchive::new(Cursor::new(bytes))
        && zip.len() <= 4096
    {
        for i in 0..zip.len() {
            if let Ok(entry) = zip.by_index_raw(i) {
                let start = entry.data_start();
                if let Some(end) = start.checked_add(entry.compressed_size())
                    && end <= bytes.len() as u64
                    && entry.compressed_size() >= 512
                {
                    points.extend([start as usize, end as usize]);
                }
            }
        }
    }
    points.sort_unstable();
    points.dedup();
    points
}

pub fn modern(db: &Connection) -> Result<bool> {
    Ok(db.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))? >= 2)
}
fn schema(db: &Connection) -> Result<i64> {
    Ok(db.query_row("PRAGMA user_version", [], |r| r.get(0))?)
}
fn chunk(db: &Connection, key: &[u8], allow_dictionary: bool) -> Result<Vec<u8>> {
    let (codec, bytes): (i64, Vec<u8>) = db.query_row(
        "SELECT compressed,data FROM chunks WHERE id=?",
        [key],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    let data = match codec {
        0 => bytes,
        1 => {
            let mut out = vec![];
            ZlibDecoder::new(bytes.as_slice())
                .take(LIMIT + 1)
                .read_to_end(&mut out)?;
            out
        }
        2 if allow_dictionary && bytes.len() > 32 => {
            let dict = chunk(db, &bytes[..32], false)?;
            ensure!(dict.len() <= 32768, "oversized dictionary");
            let mut decoder = flate2::Decompress::new(false);
            decoder.set_dictionary(&dict)?;
            let mut out = Vec::with_capacity(32769);
            let status =
                decoder.decompress_vec(&bytes[32..], &mut out, flate2::FlushDecompress::Finish)?;
            ensure!(
                status == flate2::Status::StreamEnd
                    && decoder.total_in() == (bytes.len() - 32) as u64
                    && out.len() <= 32768,
                "invalid dictionary stream"
            );
            out
        }
        _ => anyhow::bail!("unsupported or nested component encoding"),
    };
    ensure!(
        data.len() as u64 <= LIMIT && &Sha256::digest(&data)[..] == key,
        "damaged component"
    );
    Ok(data)
}

// Only reference standalone chunks from the document's first snapshot.
// Dictionary identity travels with the encoded bytes, never with a file path.
fn encode(db: &Connection, part: &[u8], reference: Option<&[u8; 32]>) -> Result<(i64, Vec<u8>)> {
    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(part)?;
    let packed = encoder.finish()?;
    let mut best = if packed.len() + 16 < part.len() {
        (1, packed)
    } else {
        (0, part.to_vec())
    };
    if let Some(key) = reference
        && (96..=32768).contains(&part.len())
    {
        let eligible: bool = db.query_row(
            "SELECT compressed IN (0,1) AND length(data)<=32768 FROM chunks WHERE id=?",
            [&key[..]],
            |r| r.get(0),
        )?;
        if eligible {
            let dictionary = chunk(db, key, false)?;
            if dictionary.len() <= 32768 {
                let mut deflater = flate2::Compress::new(Compression::default(), false);
                deflater.set_dictionary(&dictionary)?;
                let mut candidate = Vec::with_capacity(part.len() + 256);
                candidate.extend_from_slice(key);
                let result =
                    deflater.compress_vec(part, &mut candidate, flate2::FlushCompress::Finish)?;
                if result == flate2::Status::StreamEnd && candidate.len() + 16 < best.1.len() {
                    best = (2, candidate)
                }
            }
        }
    }
    Ok(best)
}
pub fn load(db: &Connection, hash: &str) -> Result<Vec<u8>> {
    let data: Vec<u8> = db.query_row("SELECT data FROM objects WHERE hash=?", [hash], |r| {
        r.get(0)
    })?;
    let bytes = if modern(db)? {
        ensure!(
            data.len().is_multiple_of(32) && data.len() <= 32 * 8193,
            "invalid manifest"
        );
        let mut out = vec![];
        for key in data.as_chunks::<32>().0 {
            let part = chunk(db, key, true)?;
            ensure!(out.len() + part.len() <= LIMIT as usize, "oversized object");
            out.extend(part);
        }
        out
    } else {
        data
    };
    ensure!(digest(&bytes) == hash, "damaged object {hash}");
    Ok(bytes)
}
pub fn put(db: &Connection, hash: &str, bytes: &[u8], root: Option<&str>) -> Result<()> {
    if !db.query_row(
        "SELECT EXISTS(SELECT 1 FROM objects WHERE hash=?)",
        [hash],
        |r| r.get::<_, bool>(0),
    )? {
        let mut manifest = vec![];
        let payload = if modern(db)? {
            let reference: Vec<u8> = if let Some(id) = root
                && schema(db)? == 3
                && id != hash
            {
                db.query_row("SELECT data FROM objects WHERE hash=?", [id], |r| r.get(0))?
            } else {
                Vec::new()
            };
            for (i, pair) in boundaries(bytes).windows(2).enumerate() {
                let part = &bytes[pair[0]..pair[1]];
                let key = Sha256::digest(part);
                manifest.extend_from_slice(&key);
                if db.query_row(
                    "SELECT EXISTS(SELECT 1 FROM chunks WHERE id=?)",
                    [&key[..]],
                    |r| r.get::<_, bool>(0),
                )? {
                    continue;
                }
                let (compressed, stored) = encode(db, part, reference.as_chunks::<32>().0.get(i))?;
                db.execute(
                    "INSERT INTO chunks VALUES(?,?,?)",
                    params![&key[..], compressed, stored],
                )?;
            }
            manifest.as_slice()
        } else {
            bytes
        };
        db.execute("INSERT INTO objects VALUES(?,?)", params![hash, payload])?;
    }
    ensure!(load(db, hash)? == bytes, "stored content mismatch");
    Ok(())
}

impl Vault {
    pub fn stats(&self) -> Result<serde_json::Value> {
        let scalar = |sql| self.0.query_row(sql, [], |r| r.get::<_, i64>(0));
        let v2 = modern(&self.0)?;
        Ok(
            serde_json::json!({"schema":scalar("PRAGMA user_version")?,"revisions":scalar("SELECT count(*) FROM revisions")?,
"dictionary_chunks":if v2{scalar("SELECT count(*) FROM chunks WHERE compressed=2")?}else{0},"objects":scalar("SELECT count(*) FROM objects")?,
"chunks":if v2{scalar("SELECT count(*) FROM chunks")?}else{0},
"payload_bytes":scalar("SELECT coalesce(sum(length(data)),0) FROM objects")?+if v2{scalar("SELECT coalesce(sum(length(data)),0) FROM chunks")?}else{0},
"database_bytes":scalar("PRAGMA page_count")?*scalar("PRAGMA page_size")?}),
        )
    }

    // Recover into a separate vault. The source snapshot supplies history, and
    // only a verified object with the exact requested hash can substitute.
    pub fn copy_to(&self, dest: &Path, repair: Option<&Path>, repack: bool) -> Result<()> {
        fs::create_dir_all(dest)?;
        let temp = tempfile::tempdir_in(dest)?;
        let snapshot = temp.path().join("snapshot");
        fs::create_dir(&snapshot)?;
        self.0.backup(
            rusqlite::DatabaseName::Main,
            snapshot.join("vault.sqlite"),
            None,
        )?;
        let src = Self::open(&snapshot)?;
        let output = if repack || repair.is_some() {
            let backup = repair.map(Self::open).transpose()?;
            if let Some(b) = &backup {
                b.verify()?;
            }
            let out = temp.path().join("rebuilt");
            Self::init(&out)?;
            let mut fresh = Self::open(&out)?;
            let tx = fresh.0.transaction()?;
            let mut stmt=src.0.prepare("SELECT o.hash, (SELECT root.hash FROM revisions r JOIN revisions root ON r.doc=root.id WHERE r.hash=o.hash ORDER BY r.id LIMIT 1) FROM objects o ORDER BY o.rowid")?;
            for h in stmt.query_map([], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?))
            })? {
                let (h, root) = h?;
                let bytes = match load(&src.0, &h) {
                    Ok(bytes) => bytes,
                    Err(err) => {
                        if let Some(b) = &backup {
                            load(&b.0, &h)?
                        } else {
                            return Err(err);
                        }
                    }
                };
                put(&tx, &h, &bytes, root.as_deref())?;
            }
            let mut rows = src
                .0
                .prepare("SELECT id,doc,parent,hash,label,created FROM revisions ORDER BY id")?;
            let mut iter = rows.query([])?;
            while let Some(row) = iter.next()? {
                tx.execute(
                    "INSERT INTO revisions VALUES(?,?,?,?,?,?)",
                    params![
                        row.get::<_, i64>(0)?,
                        row.get::<_, i64>(1)?,
                        row.get::<_, Option<i64>>(2)?,
                        row.get::<_, String>(3)?,
                        row.get::<_, String>(4)?,
                        row.get::<_, String>(5)?
                    ],
                )?;
            }
            tx.commit()?;
            fresh.verify()?;
            out
        } else {
            src.verify()?;
            snapshot.clone()
        };
        drop(src);
        let file = output.join("vault.sqlite");
        File::options()
            .read(true)
            .write(true)
            .open(&file)?
            .sync_all()?;
        fs::hard_link(file, dest.join("vault.sqlite"))?;
        #[cfg(unix)]
        File::open(dest)?.sync_all()?;
        Ok(())
    }
}
