use anyhow::{Result, ensure};
use rusqlite::{Connection, OpenFlags, params};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{Read, Write},
    path::Path,
};
pub mod review;
mod storage;
const LIMIT: u64 = 32 * 1024 * 1024;
fn digest(b: &[u8]) -> String {
    format!("{:x}", Sha256::digest(b))
}
pub struct Vault(Connection);
impl Vault {
    pub fn init(dir: &Path) -> Result<()> {
        fs::create_dir_all(dir)?;
        let p = dir.join("vault.sqlite");
        File::create_new(&p)?;
        let db = Connection::open(p)?;
        db.execute_batch("PRAGMA page_size=8192; BEGIN;
CREATE TABLE chunks(id BLOB PRIMARY KEY NOT NULL,compressed INTEGER NOT NULL,data BLOB NOT NULL);
CREATE TABLE objects(hash TEXT PRIMARY KEY NOT NULL, data BLOB NOT NULL);
CREATE TABLE revisions(id INTEGER PRIMARY KEY, doc INTEGER NOT NULL REFERENCES revisions(id), parent INTEGER REFERENCES revisions(id), hash TEXT NOT NULL REFERENCES objects(hash), label TEXT NOT NULL, created TEXT DEFAULT CURRENT_TIMESTAMP, UNIQUE(parent,hash));
PRAGMA user_version=3; COMMIT;")?;
        Ok(())
    }
    pub fn open(dir: &Path) -> Result<Self> {
        let db = Connection::open_with_flags(
            dir.join("vault.sqlite"),
            OpenFlags::SQLITE_OPEN_READ_WRITE,
        )?;
        db.execute_batch("PRAGMA foreign_keys=ON; PRAGMA synchronous=FULL;")?;
        ensure!(
            matches!(
                db.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))?,
                1..=3
            ),
            "unsupported vault"
        );
        Ok(Self(db))
    }
    pub fn capture(&mut self, path: &Path, parent: Option<i64>, label: &str) -> Result<i64> {
        self.record(Self::snapshot(path)?, parent, label)
    }
    fn snapshot(path: &Path) -> Result<Vec<u8>> {
        let f = File::open(path)?;
        let meta = f.metadata()?;
        ensure!(
            meta.is_file() && meta.len() <= LIMIT,
            "expected regular file up to 32 MiB"
        );
        let mut bytes = vec![];
        f.take(LIMIT + 1).read_to_end(&mut bytes)?;
        let after = fs::metadata(path)?;
        ensure!(
            bytes.len() as u64 == meta.len()
                && after.len() == meta.len()
                && after.modified()? == meta.modified()?,
            "file changed during capture"
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            ensure!(
                (after.dev(), after.ino()) == (meta.dev(), meta.ino()),
                "file replaced"
            );
        }
        Ok(bytes)
    }

    /// Wait for two identical samples before capturing an editor save.
    pub fn watch(
        &mut self,
        path: &Path,
        mut parent: Option<i64>,
        delay: std::time::Duration,
        once: bool,
    ) -> Result<()> {
        use std::io::Write;
        if let Some(id) = parent {
            self.read(id)?;
        }
        let mut pending = None;
        let mut recorded = None;
        let mut error = String::new();
        let mut stamp = None;
        let mut last_read = std::time::Instant::now();
        loop {
            let attempt = (|| -> Result<()> {
                let m = fs::metadata(path)?;
                let current = (m.len(), m.modified()?);
                if !once
                    && recorded.is_some()
                    && recorded == pending
                    && stamp == Some(current)
                    && last_read.elapsed() < std::time::Duration::from_secs(30)
                {
                    return Ok(());
                }
                let bytes = Self::snapshot(path)?;
                stamp = Some(current);
                last_read = std::time::Instant::now();
                let hash = digest(&bytes);
                if pending.as_ref() == Some(&hash) && recorded.as_ref() != Some(&hash) {
                    if path
                        .extension()
                        .is_some_and(|x| x.eq_ignore_ascii_case("docx"))
                    {
                        let mut archive = zip::ZipArchive::new(std::io::Cursor::new(&bytes))?;
                        ensure!(
                            archive.by_name("word/document.xml").is_ok(),
                            "incomplete DOCX package"
                        );
                    }
                    let id = self.record(
                        bytes,
                        parent,
                        &format!(
                            "Auto · {}",
                            path.file_name().unwrap_or_default().to_string_lossy()
                        ),
                    )?;
                    parent = Some(id);
                    recorded = Some(hash.clone());
                    println!("{id}");
                    std::io::stdout().flush()?;
                }
                pending = Some(hash);
                Ok(())
            })();
            match attempt {
                Err(e) if once => return Err(e),
                Err(e) => {
                    pending = None;
                    if error != e.to_string() {
                        error = e.to_string();
                        eprintln!("Waiting for stable file ({error})");
                    }
                }
                Ok(()) => error.clear(),
            }
            if once && recorded.is_some() {
                return Ok(());
            }
            std::thread::sleep(delay);
        }
    }

    fn record(&mut self, bytes: Vec<u8>, parent: Option<i64>, label: &str) -> Result<i64> {
        let hash = digest(&bytes);
        let tx = self
            .0
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let id: i64 = tx.query_row("SELECT coalesce(max(id),0)+1 FROM revisions", [], |r| {
            r.get(0)
        })?;
        let doc = if let Some(p) = parent {
            tx.query_row("SELECT doc FROM revisions WHERE id=?", [p], |r| r.get(0))?
        } else {
            id
        };
        let root: Option<String> = if parent.is_some() {
            Some(tx.query_row("SELECT hash FROM revisions WHERE id=?", [doc], |r| r.get(0))?)
        } else {
            None
        };
        storage::put(&tx, &hash, &bytes, root.as_deref())?;
        if let Some(p) = parent {
            let existing: Option<i64> = tx.query_row(
                "SELECT min(id) FROM revisions WHERE (id=?1 OR parent=?1) AND hash=?2",
                params![p, hash],
                |r| r.get(0),
            )?;
            if let Some(e) = existing {
                return Ok(e);
            }
        }
        tx.execute(
            "INSERT INTO revisions(id,doc,parent,hash,label) VALUES(?,?,?,?,?)",
            params![id, doc, parent, hash, label],
        )?;
        tx.commit()?;
        Ok(id)
    }
    pub fn history(&self, doc: Option<i64>) -> Result<Vec<serde_json::Value>> {
        let mut stmt=self.0.prepare("SELECT id,doc,parent,label,created,hash FROM revisions WHERE ?1 IS NULL OR doc=?1 ORDER BY id")?;
        let rows=stmt.query_map([doc],|r|Ok(serde_json::json!({"revision":r.get::<_,i64>(0)?,"document":r.get::<_,i64>(1)?,"parent":r.get::<_,Option<i64>>(2)?,"label":r.get::<_,String>(3)?,"utc":r.get::<_,String>(4)?,"sha256":r.get::<_,String>(5)?})))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
    fn read(&self, id: i64) -> Result<Vec<u8>> {
        let hash: String =
            self.0
                .query_row("SELECT hash FROM revisions WHERE id=?", [id], |r| r.get(0))?;
        storage::load(&self.0, &hash)
    }
    pub fn verify(&self) -> Result<usize> {
        ensure!(
            self.0
                .query_row("PRAGMA integrity_check", [], |r| r.get::<_, String>(0))?
                == "ok",
            "database corruption"
        );
        for sql in [
            "PRAGMA foreign_key_check",
            "SELECT 1 FROM revisions r LEFT JOIN revisions p ON r.parent=p.id WHERE (r.parent IS NULL AND r.doc<>r.id) OR p.doc<>r.doc OR p.id>=r.id",
        ] {
            ensure!(!self.0.prepare(sql)?.exists([])?, "invalid revision graph");
        }
        let mut stmt = self.0.prepare("SELECT hash FROM objects")?;
        let mut rows = stmt.query([])?;
        let mut n = 0;
        while let Some(row) = rows.next()? {
            let h: String = row.get(0)?;
            storage::load(&self.0, &h)?;
            n += 1;
        }
        Ok(n)
    }
    pub fn restore(&self, id: i64, out: &Path) -> Result<()> {
        let b = self.read(id)?;
        publish(out, &b)
    }
    pub fn export(&self, ids: [i64; 3], choices: &serde_json::Value, out: &Path) -> Result<()> {
        let bytes = review::export(&self.inputs(ids)?, choices)?;
        publish(out, &bytes)
    }
    pub fn compare(&self, base: i64, left: i64, right: i64) -> Result<serde_json::Value> {
        review::analyze(&self.inputs([base, left, right])?)
    }
    /// Include the original paragraphs and table placement for the local reader.
    pub fn workspace(&self, ids: [i64; 3]) -> Result<serde_json::Value> {
        review::analyze_with_context(&self.inputs(ids)?, true)
    }
    fn inputs(&self, [base, left, right]: [i64; 3]) -> Result<[Vec<u8>; 3]> {
        for id in [left, right] {
            ensure!(
                id == base
                    || self.0.query_row(
                        "WITH RECURSIVE lineage(id) AS (
                         SELECT ?2 UNION ALL
                         SELECT parent FROM revisions r JOIN lineage l ON r.id=l.id
                         WHERE parent < r.id AND parent>=?1
                         ) SELECT EXISTS(SELECT 1 FROM lineage WHERE id=?1)",
                        params![base, id],
                        |r| r.get::<_, bool>(0)
                    )?,
                "both revisions must descend from the selected base"
            );
        }
        Ok([self.read(base)?, self.read(left)?, self.read(right)?])
    }
}
pub fn publish(out: &Path, b: &[u8]) -> Result<()> {
    let dir = out
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
    tmp.write_all(b)?;
    tmp.as_file().sync_all()?;
    ensure!(fs::read(tmp.path())? == b, "restore verification failed");
    tmp.persist_noclobber(out)?;
    #[cfg(unix)]
    File::open(dir)?.sync_all()?;
    Ok(())
}
