use serde_json::{Value, json};
use std::{fs, io::Write, path::Path, process::Command};
use zip::{ZipWriter, write::FileOptions};
fn fixture(path: &Path, lines: &str) {
    let body = lines
        .split('|')
        .map(|s| format!("<w:p><w:r><w:t>{s}</w:t></w:r></w:p>"))
        .collect::<String>();
    package(path, &body, None);
}
fn package(path: &Path, body: &str, media: Option<&[u8]>) {
    let mut zip = ZipWriter::new(fs::File::create(path).unwrap());
    if let Some(bytes) = media {
        zip.start_file("word/media/image1.png", FileOptions::default())
            .unwrap();
        zip.write_all(bytes).unwrap();
    }
    let xml = format!(
        r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>{body}</w:body></w:document>"#
    );
    for (name, text) in [
        (
            "[Content_Types].xml",
            r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>"#,
        ),
        (
            "_rels/.rels",
            r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#,
        ),
        ("word/document.xml", &xml),
    ] {
        zip.start_file(name, FileOptions::default()).unwrap();
        zip.write_all(text.as_bytes()).unwrap();
    }
    zip.finish().unwrap();
}
fn run(dir: &Path, args: &str) -> String {
    let fail = args.starts_with('!');
    let out = Command::new(env!("CARGO_BIN_EXE_docgit"))
        .current_dir(dir)
        .args(args.trim_start_matches('!').split_whitespace())
        .output()
        .unwrap();
    assert_eq!(
        out.status.code(),
        Some(if fail { 1 } else { 0 }),
        "{args} {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap().trim().to_owned()
}
#[test]
fn review_cases() {
    for (b, l, r, kinds) in [
        ("A|B|C", "A|X|B|C", "A|B|C2", json!(["left", "right"])),
        ("100", "80", "90", json!(["conflict"])),
        ("100", "90", "90", json!(["both"])),
        ("A|B|B", "A|B", "A|B|B", json!(["ambiguous"])),
        ("A|B", "A", "A|C", json!(["conflict"])),
    ] {
        let tmp = tempfile::tempdir().unwrap();
        let d = tmp.path();
        run(d, "init v");
        for (name, lines) in [("base", b), ("left", l), ("right", r)] {
            fixture(&d.join(name), lines);
        }
        let base = run(d, "capture v base --new");
        let left = run(d, "capture v left --parent 1");
        let right = run(d, "capture v right --parent 1");
        for (name, id) in [("base", &base), ("left", &left), ("right", &right)] {
            run(d, &format!("restore v {id} --out {name}.docx"));
            assert_eq!(
                fs::read(d.join(name)).unwrap(),
                fs::read(d.join(format!("{name}.docx"))).unwrap()
            );
        }
        let report: Value = serde_json::from_str(&run(
            d,
            &format!("review v --base 1 --left {left} --right {right} --json"),
        ))
        .unwrap();
        let actual: Vec<_> = report["changes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|x| &x["kind"])
            .collect();
        assert_eq!(json!(actual), kinds);
        if b == "A|B|C" {
            assert_eq!(report["changes"][0]["base_start"], 2);
            assert_eq!(report["changes"][1]["base_start"], 3);
        }
    }
}
#[test]
fn recovery() {
    let tmp = tempfile::tempdir().unwrap();
    let d = tmp.path();
    run(d, "init v");
    run(d, "!init v");
    fs::write(d.join("input"), b"one").unwrap();
    assert_eq!(run(d, "capture v input --new"), "1");
    assert_eq!(run(d, "capture v input --parent 1"), "1");
    fs::write(d.join("input"), b"two").unwrap();
    assert_eq!(run(d, "capture v input --parent 1"), "2");
    assert_eq!(run(d, "capture v input --parent 1"), "2");
    run(d, "!restore v 1 --out input");
    assert_eq!(fs::read(d.join("input")).unwrap(), b"two");
    run(d, "verify v");
    let rows: Value = serde_json::from_str(&run(d, "history v --document 1")).unwrap();
    assert_eq!(rows.as_array().unwrap().len(), 2);
    rusqlite::Connection::open(d.join("v/vault.sqlite"))
        .unwrap()
        .execute("UPDATE objects SET data=x'00'", [])
        .unwrap();
    run(d, "!verify v");
    run(d, "!restore v 1 --out damaged");
    assert!(!d.join("damaged").exists());
}

fn review_xml(b: &str, l: &str, r: &str) -> Value {
    let tmp = tempfile::tempdir().unwrap();
    let docs = [b, l, r].map(|body| {
        let path = tmp.path().join("doc.docx");
        package(&path, body, None);
        fs::read(path).unwrap()
    });
    docgit::review::compare(docs).unwrap()
}

#[test]
fn independent_cells_and_unsafe_topology() {
    let tbl = |a: &str, b: &str| {
        format!(
            "<w:tbl><w:tr><w:tc><w:p><w:r><w:t>{a}</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>{b}</w:t></w:r></w:p></w:tc></w:tr></w:tbl>"
        )
    };
    let base = tbl("A", "B");
    let v = review_xml(&base, &tbl("X", "B"), &tbl("A", "Y"));
    assert_eq!(v["changes"], json!([]));
    assert_eq!(v["table_changes"][0]["kind"], "left");
    assert_eq!(v["table_changes"][1]["kind"], "right");
    assert_eq!(v["table_changes"][1]["column"], 2);
    let merged = base.replacen(
        "<w:tc>",
        r#"<w:tc><w:tcPr><w:gridSpan w:val="2"/></w:tcPr>"#,
        1,
    );
    for other in [merged, format!("{base}{base}")] {
        assert_eq!(
            review_xml(&base, &other, &base)["table_changes"][0]["kind"],
            "manual_review"
        );
    }
}

#[test]
fn formatting_without_text_edit() {
    let base = "<w:p><w:r><w:t>ሰላም</w:t></w:r></w:p>";
    let highlighted = base.replace(
        "<w:r>",
        r#"<w:r><w:rPr><w:highlight w:val="yellow"/></w:rPr>"#,
    );
    let v = review_xml(base, &highlighted, base);
    assert_eq!(v["style_changes"][0]["kind"], "left");
    assert!(v["draft_blocked"].is_null());
    assert_eq!(v["changes"], json!([]));
    assert_eq!(
        v["formatting"]["left"][0]["properties"],
        json!([["highlight", "yellow"]])
    );
}

#[test]
fn tracked_replacement() {
    let base = "<w:p><w:r><w:t>old</w:t></w:r></w:p>";
    let edited = r#"<w:p><w:del w:id="1" w:author="A"><w:r><w:delText>old</w:delText></w:r></w:del><w:ins w:id="2" w:author="B"><w:r><w:t>new</w:t></w:r></w:ins></w:p>"#;
    let v = review_xml(base, edited, base);
    assert_eq!(v["changes"][0]["left"], json!(["new"]));
    assert_eq!(v["tracked_changes"]["left"][0]["text"], "old");
    assert_eq!(v["tracked_changes"]["left"][1]["author"], "B");
}

#[test]
fn media_inventory() {
    let tmp = tempfile::tempdir().unwrap();
    let docs = [Some(&b"first"[..]), Some(&b"changed"[..]), None].map(|media| {
        let path = tmp.path().join("doc.docx");
        package(&path, "<w:p/>", media);
        fs::read(path).unwrap()
    });
    let report = docgit::review::compare(docs).unwrap();
    let part = &report["changed_parts"][0];
    assert_eq!(part["category"], "media");
    assert_eq!(part["side"], "both_different");
    assert!(part["right"].is_null());
    assert_ne!(part["base"], part["left"]);
}

#[test]
fn selective_draft_and_report() {
    let tmp = tempfile::tempdir().unwrap();
    let d = tmp.path();
    run(d, "init v");
    for (name, text) in [
        ("base", "Old title|Budget 300|A &amp; B|Before"),
        ("left", "New title|Budget 300|A &amp; B|&lt;/script&gt;"),
        ("right", "Old title|Budget 450|A &amp; B|After"),
    ] {
        fixture(&d.join(name), text);
    }
    run(d, "capture v base --new");
    run(d, "capture v left --parent 1");
    run(d, "capture v right --parent 1");
    let args = "v --base 1 --left 2 --right 3";
    let report: Value = serde_json::from_str(&run(d, &format!("review {args} --json"))).unwrap();
    assert!(report["draft_blocked"].is_null(), "{report}");
    assert_eq!(report["changes"].as_array().unwrap().len(), 3);
    assert_eq!(
        report["changes"][1]["words"]["right"],
        json!([["equal", "Budget "], ["delete", "300"], ["insert", "450"]])
    );
    run(d, &format!("review {args} --html review.html"));
    let html = fs::read_to_string(d.join("review.html")).unwrap();
    assert!(html.contains(r"\u003c/script>"));
    let draft = format!("draft {args} --decisions choices.json --out draft.docx");
    for choices in [json!(["left"]), json!(["left", "right", "left"])] {
        fs::write(
            d.join("choices.json"),
            json!({"review_id":report["review_id"],"choices":choices}).to_string(),
        )
        .unwrap();
        if choices.as_array().unwrap().len() == 1 {
            run(d, &format!("!{draft}"));
        }
    }
    run(d, &format!("!{}", draft.replace("--left 2", "--left 1")));
    run(d, &draft);
    run(d, &format!("!{draft}"));
    fixture(
        &d.join("expected"),
        "New title|Budget 450|A &amp; B|&lt;/script&gt;",
    );
    let expected = fs::read(d.join("expected")).unwrap();
    let result = docgit::review::compare([
        expected.clone(),
        expected,
        fs::read(d.join("draft.docx")).unwrap(),
    ])
    .unwrap();
    assert_eq!(result["changed_parts"], json!([]));
    run(d, "verify v");
}

#[test]
fn ordinary_body_edits_support_structural_export() {
    let tmp = tempfile::tempdir().unwrap();
    let doc = |s| {
        let path = tmp.path().join("sample");
        fixture(&path, s);
        fs::read(path).unwrap()
    };
    let report = docgit::review::compare([doc("A|B|C"), doc("B|C|A"), doc("A|B|C")]).unwrap();
    assert_eq!(report["possible_moves"][0]["from"], 1);
    assert_eq!(report["possible_moves"][0]["to"], 3);
    assert!(report["draft_blocked"].is_null(), "{report}");
    let report = docgit::review::compare([doc("A|B"), doc("X|A|B"), doc("A|B")]).unwrap();
    assert!(report["draft_blocked"].is_null(), "{report}");
}

#[test]
fn watch_stable_save_and_atomic_replacement() {
    let tmp = tempfile::tempdir().unwrap();
    let d = tmp.path();
    run(d, "init v");
    fixture(&d.join("draft.docx"), "first");
    assert_eq!(
        run(d, "watch v draft.docx --new --once --interval 100"),
        "1"
    );
    assert_eq!(
        run(d, "watch v draft.docx --parent 1 --once --interval 100"),
        "1"
    );
    fixture(&d.join("temp.docx"), "second");
    fs::rename(d.join("temp.docx"), d.join("draft.docx")).unwrap();
    assert_eq!(
        run(d, "watch v draft.docx --parent 1 --once --interval 100"),
        "2"
    );
    fs::write(d.join("draft.docx"), b"incomplete").unwrap();
    run(d, "!watch v draft.docx --parent 2 --once --interval 100");
    run(d, "verify v");
    let rows: Value = serde_json::from_str(&run(d, "history v")).unwrap();
    assert_eq!(rows.as_array().unwrap().len(), 2);
    assert_eq!(rows[1]["parent"], 1);
}

#[test]
fn formatted_paragraph_and_table_export() {
    let tmp = tempfile::tempdir().unwrap();
    let d = tmp.path();
    run(d, "init v");
    for (name, amount, cell) in [
        ("base", "10", "old"),
        ("left", "15", "old"),
        ("right", "10", "new"),
    ] {
        let body = format!(
            "<w:p><w:r><w:rPr><w:b/></w:rPr><w:t>Budget</w:t></w:r><w:r><w:rPr><w:i/></w:rPr><w:t>{amount}</w:t></w:r></w:p><w:tbl><w:tr><w:tc><w:p><w:r><w:rPr><w:kern w:val=\"0\"/></w:rPr><w:t>{cell}</w:t></w:r></w:p></w:tc></w:tr></w:tbl>"
        );
        package(&d.join(name), &body, Some(b"static image"));
        run(
            d,
            &format!(
                "capture v {name} {}",
                if name == "base" {
                    "--new"
                } else {
                    "--parent 1"
                }
            ),
        );
    }
    let args = "v --base 1 --left 2 --right 3";
    let r: Value = serde_json::from_str(&run(d, &format!("review {args} --json"))).unwrap();
    assert!(r["draft_blocked"].is_null(), "{r}");
    fs::write(
        d.join("choices"),
        json!({"review_id":r["review_id"],"choices":["left","right"]}).to_string(),
    )
    .unwrap();
    run(
        d,
        &format!("draft {args} --decisions choices --out draft.docx"),
    );
    let mut zip = zip::ZipArchive::new(fs::File::open(d.join("draft.docx")).unwrap()).unwrap();
    let xml = std::io::read_to_string(zip.by_name("word/document.xml").unwrap()).unwrap();
    assert!(
        xml.contains("<w:b/>")
            && xml.contains("<w:i/>")
            && xml.contains(">15<")
            && xml.contains(">new<")
    );
}

#[test]
fn review_across_saves_rejects_unrelated_base() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    run(d, "init v");
    for (text, opts) in [
        ("A", "--new"),
        ("B", "--parent 1"),
        ("C", "--parent 2"),
        ("D", "--parent 1"),
        ("E", "--new"),
    ] {
        fixture(&d.join("input.docx"), text);
        run(d, &format!("capture v input.docx {opts}"));
    }
    run(d, "review v --base 1 --left 3 --right 4");
    run(d, "!review v --base 2 --left 3 --right 4");
    run(d, "!review v --base 1 --left 3 --right 5");
}

#[test]
fn structural_choices_preserve_the_expected_sequence() {
    for (left, right, choices, expected) in [
        ("A|X|B|C", "A|B|D", vec!["left", "right"], "A|X|B|D"),
        ("A|C", "A|B|C", vec!["left"], "A|C"),
        ("B|C|A", "A|B|C", vec!["left", "left"], "B|C|A"),
    ] {
        let t = tempfile::tempdir().unwrap();
        let d = t.path();
        run(d, "init v");
        for (name, lines) in [("base", "A|B|C"), ("left", left), ("right", right)] {
            fixture(&d.join(name), lines);
            run(
                d,
                &format!(
                    "capture v {name} {}",
                    if name == "base" {
                        "--new"
                    } else {
                        "--parent 1"
                    }
                ),
            );
        }
        let opts = if right == "A|B|C" {
            "v --base 1 --left 2 --right 1"
        } else {
            "v --base 1 --left 2 --right 3"
        };
        let report: Value =
            serde_json::from_str(&run(d, &format!("review {opts} --json"))).unwrap();
        assert!(report["draft_blocked"].is_null(), "{report}");
        let draft = format!("draft {opts} --decisions decisions --out merged");
        if left == "B|C|A" {
            fs::write(
                d.join("decisions"),
                json!({"review_id":report["review_id"],"choices":["left","base"]}).to_string(),
            )
            .unwrap();
            run(d, &format!("!{draft}"));
        }
        fs::write(
            d.join("decisions"),
            json!({"review_id":report["review_id"],"choices":choices}).to_string(),
        )
        .unwrap();
        run(d, &draft);
        fixture(&d.join("wanted"), expected);
        let wanted = fs::read(d.join("wanted")).unwrap();
        let diff =
            docgit::review::compare([wanted.clone(), wanted, fs::read(d.join("merged")).unwrap()])
                .unwrap();
        assert_eq!(diff["changed_parts"], json!([]));
    }
}

#[test]
fn backup_and_repair_preserve_later_saves() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    run(d, "init v");
    fs::write(d.join("input"), b"original").unwrap();
    run(d, "capture v input --new");
    run(d, "backup v --out safe");
    run(d, "!backup v --out safe");
    fs::write(d.join("input"), b"later").unwrap();
    run(d, "capture v input --parent 1");
    let db = rusqlite::Connection::open(d.join("v/vault.sqlite")).unwrap();
    db.execute(
        "UPDATE chunks SET data=x'00' WHERE data=?",
        [b"original".as_slice()],
    )
    .unwrap();
    run(d, "!verify v");
    run(d, "!backup v --out bad");
    assert!(!d.join("bad/vault.sqlite").exists());
    run(d, "recover v --from safe --out repaired");
    run(d, "verify repaired");
    run(d, "!verify v");
    for (i, text) in [(1, "original"), (2, "later")] {
        run(d, &format!("restore repaired {i} --out file{i}"));
        assert_eq!(
            fs::read_to_string(d.join(format!("file{i}"))).unwrap(),
            text
        );
    }
    run(d, "repack repaired --out packed");
    assert_eq!(run(d, "history packed"), run(d, "history repaired"));
}

#[test]
fn old_vault_migration_and_crash_rollback() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    run(d, "init v");
    let db = rusqlite::Connection::open(d.join("v/vault.sqlite")).unwrap();
    db.execute_batch("DROP TABLE chunks; PRAGMA user_version=1;")
        .unwrap();
    fs::write(d.join("data"), vec![33; 4096]).unwrap();
    run(d, "capture v data --new");
    run(d, "repack v --out packed");
    run(d, "restore packed 1 --out output");
    assert_eq!(fs::read(d.join("output")).unwrap(), vec![33; 4096]);
    let status = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "simulate_crash"])
        .env("DOCGIT_CRASH_TEST", d.join("packed/vault.sqlite"))
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(42));
    run(d, "verify packed");
    assert_eq!(run(d, "history packed"), run(d, "history v"));
}

#[test]
fn simulate_crash() {
    if let Some(p) = std::env::var_os("DOCGIT_CRASH_TEST") {
        let db = rusqlite::Connection::open(p).unwrap();
        db.execute_batch("PRAGMA cache_size=1; BEGIN IMMEDIATE; DELETE FROM revisions; UPDATE chunks SET data=zeroblob(500000);").unwrap();
        std::process::exit(42);
    }
}

#[test]
fn changed_comment_and_changed_tracked_run_are_read_only() {
    let plain = "<w:p><w:r><w:t>old</w:t></w:r></w:p>";
    let tracked =
        r#"<w:p><w:ins w:id="4" w:author="Review"><w:r><w:t>new</w:t></w:r></w:ins></w:p>"#;
    assert!(review_xml(plain, tracked, plain)["draft_blocked"].is_string());
    let t = tempfile::tempdir().unwrap();
    let make = |text: &str| {
        let file = t.path().join("input");
        package(&file, plain, None);
        let mut zip = ZipWriter::new_append(
            fs::File::options()
                .read(true)
                .write(true)
                .open(&file)
                .unwrap(),
        )
        .unwrap();
        zip.start_file("word/comments.xml", FileOptions::default())
            .unwrap();
        write!(zip,r#"<w:comments xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:comment w:id="7" w:author="Author"><w:p><w:r><w:t>{text}</w:t></w:r></w:p></w:comment></w:comments>"#).unwrap();
        zip.finish().unwrap();
        fs::read(file).unwrap()
    };
    let r = docgit::review::compare([make("Before"), make("After"), make("Before")]).unwrap();
    assert!(r["draft_blocked"].is_string());
    assert_eq!(r["annotations"]["left"]["comments"][0]["text"], "After");
}

#[test]
fn duplicate_paragraph_ids_cannot_be_published() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    run(d, "init v");
    for (name, x, y, a, b) in [
        ("base", 1, 2, "A", "B"),
        ("left", 3, 2, "X", "B"),
        ("right", 1, 3, "A", "Y"),
    ] {
        let body = format!(
            r#"<w:p xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml" w14:paraId="{x:08}"><w:r><w:t>{a}</w:t></w:r></w:p><w:p xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml" w14:paraId="{y:08}"><w:r><w:t>{b}</w:t></w:r></w:p>"#
        );
        package(&d.join(name), &body, None);
        run(
            d,
            &format!(
                "capture v {name} {}",
                if name == "base" {
                    "--new"
                } else {
                    "--parent 1"
                }
            ),
        );
    }
    let args = "v --base 1 --left 2 --right 3";
    let report: Value = serde_json::from_str(&run(d, &format!("review {args} --json"))).unwrap();
    assert!(report["draft_blocked"].is_null());
    fs::write(
        d.join("choices"),
        json!({"review_id":report["review_id"],"choices":["left","right"]}).to_string(),
    )
    .unwrap();
    run(
        d,
        &format!("!draft {args} --decisions choices --out invalid.docx"),
    );
    assert!(!d.join("invalid.docx").exists());
}

fn three_drafts(dir: &Path, lines: [&str; 3]) -> Value {
    run(dir, "init v");
    for (name, text) in ["sent", "a", "b"].into_iter().zip(lines) {
        fixture(&dir.join(name), text);
        run(
            dir,
            &format!(
                "capture v {name} {}",
                if name == "sent" {
                    "--new"
                } else {
                    "--parent 1"
                }
            ),
        );
    }
    serde_json::from_str(&run(dir, "review v --base 1 --left 2 --right 3 --json")).unwrap()
}
fn check_draft(dir: &Path, r: &Value, picks: Value, expected: &str) {
    fs::write(
        dir.join("picks"),
        json!({"review_id":r["review_id"],"choices":picks}).to_string(),
    )
    .unwrap();
    run(
        dir,
        "draft v --base 1 --left 2 --right 3 --decisions picks --out result.docx",
    );
    fixture(&dir.join("expected"), expected);
    let bytes = fs::read(dir.join("expected")).unwrap();
    let diff = docgit::review::compare([
        bytes.clone(),
        bytes,
        fs::read(dir.join("result.docx")).unwrap(),
    ])
    .unwrap();
    assert_eq!(diff["changes"], json!([]));
}
#[test]
fn independent_move_and_edit() {
    let tmp = tempfile::tempdir().unwrap();
    let d = tmp.path();
    let report = three_drafts(d, ["A|B|C|D|E", "B|C|A|D|E", "A|B|C|D|Updated"]);
    let rows = report["changes"].as_array().unwrap();
    assert_eq!(rows.len(), 3);
    assert!(rows[0]["move_group"].is_number());
    assert_eq!(rows[0]["move_group"], rows[1]["move_group"]);
    assert!(rows[2]["move_group"].is_null());
    check_draft(
        d,
        &report,
        json!(["left", "left", "right"]),
        "B|C|A|D|Updated",
    );
}
#[test]
fn combine_independent_words() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    let r = three_drafts(
        d,
        [
            "Meet on Monday at 5",
            "Meet on Friday at 5",
            "Meet on Monday at 7",
        ],
    );
    assert_eq!(r["changes"][0]["combined"][0], "Meet on Friday at 7");
    check_draft(d, &r, json!(["combined"]), "Meet on Friday at 7");
    let t = tempfile::tempdir().unwrap();
    let r = three_drafts(t.path(), ["Cost 100", "Cost 110", "Cost 105"]);
    assert!(r["changes"][0]["combined"].is_null());
}
#[test]
fn compressed_history_and_damage() {
    let tmp = tempfile::tempdir().unwrap();
    let d = tmp.path();
    run(d, "init v");
    let mut data = (0..5000u32)
        .map(|n| n.wrapping_mul(2654435761).rotate_left(n % 31) as u8)
        .collect::<Vec<_>>();
    for i in 0..12 {
        data[i] = data[i].wrapping_add(1);
        fs::write(d.join("in"), &data).unwrap();
        run(
            d,
            &format!(
                "capture v in {}",
                if i == 0 {
                    "--new".to_string()
                } else {
                    format!("--parent {i}")
                }
            ),
        );
    }
    let stats: Value = serde_json::from_str(&run(d, "stats v")).unwrap();
    assert!(stats["dictionary_chunks"].as_u64().unwrap() > 0);
    run(d, "verify v");
    run(d, "backup v --out safe");
    let db = rusqlite::Connection::open(d.join("v/vault.sqlite")).unwrap();
    db.execute("UPDATE chunks SET data=id||x'00' WHERE compressed=2", [])
        .unwrap();
    run(d, "!verify v");
    run(d, "recover v --from safe --out fresh");
    run(d, "restore fresh 12 --out restored");
    assert_eq!(fs::read(d.join("restored")).unwrap(), data);
}

#[test]
fn web_links_are_one_reviewed_set_and_other_targets_block() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    run(d, "init v");
    for (name, url) in [
        ("base", "https://example.org/old"),
        ("edited", "https://example.org/new"),
        ("bad", "file:///other"),
    ] {
        let file = d.join(name);
        fixture(&file, "A");
        let mut zip = ZipWriter::new_append(
            fs::File::options()
                .read(true)
                .write(true)
                .open(file)
                .unwrap(),
        )
        .unwrap();
        zip.start_file("word/_rels/document.xml.rels", FileOptions::default())
            .unwrap();
        write!(zip,r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink" Target="{url}" TargetMode="External"/></Relationships>"#).unwrap();
        zip.finish().unwrap();
        run(
            d,
            &format!(
                "capture v {name} {}",
                if name == "base" {
                    "--new"
                } else {
                    "--parent 1"
                }
            ),
        );
    }
    let opts = "v --base 1 --left 2 --right 1";
    let report: Value = serde_json::from_str(&run(d, &format!("review {opts} --json"))).unwrap();
    assert_eq!(
        report["link_changes"][0]["left"][0],
        "rId1 → https://example.org/new"
    );
    fs::write(
        d.join("picks"),
        json!({"review_id":report["review_id"],"choices":["left"]}).to_string(),
    )
    .unwrap();
    run(d, &format!("draft {opts} --decisions picks --out merged"));
    let mut zip = zip::ZipArchive::new(fs::File::open(d.join("merged")).unwrap()).unwrap();
    assert!(
        std::io::read_to_string(zip.by_name("word/_rels/document.xml.rels").unwrap())
            .unwrap()
            .contains("example.org/new")
    );
    let blocked: Value =
        serde_json::from_str(&run(d, "review v --base 1 --left 3 --right 1 --json")).unwrap();
    assert!(blocked["draft_blocked"].is_string());
}
#[test]
fn legacy_v2_remains_readable_and_repacks_separately() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    run(d, "init v");
    rusqlite::Connection::open(d.join("v/vault.sqlite"))
        .unwrap()
        .execute_batch("PRAGMA user_version=2;")
        .unwrap();
    fixture(&d.join("input"), "Old content");
    run(d, "capture v input --new");
    run(d, "repack v --out upgraded");
    for (name, version) in [("v", 2), ("upgraded", 3)] {
        let stats: Value = serde_json::from_str(&run(d, &format!("stats {name}"))).unwrap();
        assert_eq!(stats["schema"], version);
        run(d, &format!("restore {name} 1 --out {name}.docx"));
        assert_eq!(
            fs::read(d.join(format!("{name}.docx"))).unwrap(),
            fs::read(d.join("input")).unwrap()
        );
    }
}

#[test]
fn workspace_includes_reading_context_only_on_request() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    run(dir, "init v");
    for (name, change) in [("original", "one"), ("revised", "two")] {
        let body = format!(
            r#"<w:p><w:pPr><w:pStyle w:val="Heading1"/></w:pPr><w:r><w:t>Private heading</w:t></w:r></w:p><w:tbl><w:tr><w:tc><w:p><w:r><w:t>cell</w:t></w:r></w:p></w:tc></w:tr></w:tbl><w:p><w:r><w:t>{change}</w:t></w:r></w:p>"#
        );
        package(&dir.join(name), &body, None);
    }
    run(dir, "capture v original --new");
    run(dir, "capture v revised --parent 1");
    let cmd = "review v --base 1 --left 2 --right 1";
    let ordinary = run(dir, &format!("{cmd} --json"));
    assert!(!ordinary.contains("Private heading"));
    let view: Value = serde_json::from_str(&run(dir, &format!("{cmd} --workspace"))).unwrap();
    let context = &view["context"];
    assert_eq!(context["body"], json!(["Private heading", "one"]));
    assert_eq!(context["headings"]["0"], "heading");
    assert_eq!(context["tables"][0][0][0], json!(["cell"]));
    assert_eq!(context["table_after"], json!([1]));
    let normal: Value = serde_json::from_str(&ordinary).unwrap();
    assert_eq!(normal["review_id"], view["review_id"]);
}

#[test]
fn desktop_export_stdin_requires_matching_inputs_and_fresh_destination() {
    use std::process::Stdio;
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    run(dir, "init v");
    fixture(&dir.join("before"), "Alpha");
    fixture(&dir.join("after"), "Beta");
    run(dir, "capture v before --new");
    run(dir, "capture v after --parent 1");
    let args = "v --base 1 --left 2 --right 1";
    let view: Value =
        serde_json::from_str(&run(dir, &format!("review {args} --workspace"))).unwrap();
    let export = |id: &str| {
        let mut child = Command::new(env!("CARGO_BIN_EXE_docgit"))
            .args(format!("draft {args} --stdin --out saved.docx").split_whitespace())
            .current_dir(dir)
            .stdin(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let answer = json!({"review_id":id, "choices":["left"]});
        serde_json::to_writer(child.stdin.take().unwrap(), &answer).unwrap();
        child.wait_with_output().unwrap().status.success()
    };
    assert!(!export("not-this-review"));
    assert!(!dir.join("saved.docx").exists());
    let id = view["review_id"].as_str().unwrap();
    assert!(export(id));
    let published = fs::read(dir.join("saved.docx")).unwrap();
    assert!(!export(id));
    assert_eq!(fs::read(dir.join("saved.docx")).unwrap(), published);
}
