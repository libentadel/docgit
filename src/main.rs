use anyhow::Result;
use clap::{Command, arg};
use docgit::Vault;
use std::path::Path;
fn main() -> Result<()> {
    let sub = |name| Command::new(name).arg(arg!(<vault> "Local vault directory"));
    let app = Command::new("docgit")
        .version(env!("CARGO_PKG_VERSION"))
        .subcommand_required(true)
        .subcommand(sub("init").about("Create a vault"))
        .subcommand(
            sub("capture")
                .about("Save original bytes and print revision ID")
                .arg(arg!(<file>))
                .arg(
                    arg!(--new)
                        .required_unless_present("parent")
                        .conflicts_with("parent"),
                )
                .arg(arg!(--parent <ID>))
                .arg(arg!(--label <TEXT>)),
        )
        .subcommand(
            sub("watch")
                .about("Capture stable file saves until Ctrl-C; prints revision IDs")
                .arg(arg!(<file>))
                .arg(
                    arg!(--new)
                        .required_unless_present("parent")
                        .conflicts_with("parent"),
                )
                .arg(arg!(--parent <ID>))
                .arg(arg!(--once "Stop after the first stable capture"))
                .arg(arg!(--interval <MILLISECONDS>).default_value("1000")),
        )
        .subcommand(sub("history").arg(arg!(--document <ID>)))
        .subcommand(sub("verify"))
        .subcommand(sub("stats"))
        .subcommand(
            sub("backup")
                .about("Create a verified standalone vault")
                .arg(arg!(--out <DIR>).required(true)),
        )
        .subcommand(
            sub("repack")
                .about("Rebuild in a separate compressed vault")
                .arg(arg!(--out <DIR>).required(true)),
        )
        .subcommand(
            sub("recover")
                .about("Repair damaged objects in a separate copy")
                .arg(arg!(--from <BACKUP>).required(true))
                .arg(arg!(--out <DIR>).required(true)),
        )
        .subcommand(
            sub("restore")
                .arg(arg!(<revision>))
                .arg(arg!(--out <FILE>).required(true)),
        )
        .subcommand(
            sub("review")
                .about("Compare two descendants of the selected revision")
                .arg(arg!(--base <ID>).required(true))
                .arg(arg!(--left <ID>).required(true))
                .arg(arg!(--right <ID>).required(true))
                .arg(arg!(--html <FILE>).conflicts_with("json"))
                .arg(arg!(--json))
                .arg(
                    arg!(--workspace "JSON with unchanged body and tables for local display")
                        .conflicts_with_all(["html", "json"]),
                ),
        )
        .subcommand(
            sub("draft")
                .about("Write a separate DOCX from reviewed decisions")
                .arg(arg!(--base <ID>).required(true))
                .arg(arg!(--left <ID>).required(true))
                .arg(arg!(--right <ID>).required(true))
                .arg(arg!(--decisions <FILE>).required_unless_present("stdin"))
                .arg(arg!(--stdin "Read decisions from standard input").conflicts_with("decisions"))
                .arg(arg!(--out <FILE>).required(true)),
        );
    let matches = app.get_matches();
    let (cmd, m) = matches.subcommand().unwrap();
    let get = |k| m.get_one::<String>(k).map(String::as_str);
    let val = |k| get(k).unwrap();
    let dir = Path::new(val("vault"));
    if cmd == "init" {
        return Vault::init(dir);
    }
    let mut v = Vault::open(dir)?;
    match cmd {
        "stats" => println!("{:#}", v.stats()?),
        "backup" | "recover" | "repack" => v.copy_to(
            Path::new(val("out")),
            if cmd == "recover" {
                Some(Path::new(val("from")))
            } else {
                None
            },
            cmd == "repack",
        )?,
        "watch" => {
            let interval = val("interval").parse()?;
            anyhow::ensure!(
                (100..=60000).contains(&interval),
                "interval must be 100 to 60000 milliseconds"
            );
            v.watch(
                Path::new(val("file")),
                get("parent").map(str::parse).transpose()?,
                std::time::Duration::from_millis(interval),
                m.get_flag("once"),
            )?;
        }
        "capture" => {
            let p = Path::new(val("file"));
            println!(
                "{}",
                v.capture(
                    p,
                    get("parent").map(str::parse).transpose()?,
                    get("label").unwrap_or_else(|| p
                        .file_name()
                        .and_then(|x| x.to_str())
                        .unwrap_or("draft"))
                )?
            )
        }
        "history" => println!(
            "{}",
            serde_json::to_string_pretty(
                &v.history(get("document").map(str::parse).transpose()?)?
            )?
        ),
        "verify" => println!("Verified {} distinct objects", v.verify()?),
        "restore" => v.restore(val("revision").parse()?, Path::new(val("out")))?,
        "draft" => v.export(
            [
                val("base").parse()?,
                val("left").parse()?,
                val("right").parse()?,
            ],
            &if m.get_flag("stdin") {
                serde_json::from_reader(std::io::stdin().lock())?
            } else {
                serde_json::from_slice(&std::fs::read(val("decisions"))?)?
            },
            Path::new(val("out")),
        )?,
        "review" => {
            let ids = [
                val("base").parse()?,
                val("left").parse()?,
                val("right").parse()?,
            ];
            if m.get_flag("workspace") {
                serde_json::to_writer(std::io::stdout().lock(), &v.workspace(ids)?)?;
                return Ok(());
            }
            let report = v.compare(ids[0], ids[1], ids[2])?;
            if let Some(path) = get("html") {
                let data = report.to_string().replace('<', r"\u003c");
                docgit::publish(
                    Path::new(path),
                    include_str!("report.html")
                        .replace("__REPORT__", &data)
                        .as_bytes(),
                )?;
            } else if m.get_flag("json") {
                println!("{report}")
            } else {
                println!("{report:#}")
            }
        }
        _ => unreachable!(),
    }
    Ok(())
}
