# DocGit CLI and engine reference

[Project overview](../README.md) · [Desktop guide](../desktop/README.md)

Run the commands below from the repository root.

## CLI

Local snapshot, visual review and limited DOCX draft export prototype. Build from this directory with Cargo and system SQLite development libraries. The first build needs the dependencies cached or an internet connection. The CLI runs offline.

```sh
cargo build --locked
cargo test --locked
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
```

## Try a fresh vault

Use copies of three drafts. Replace the paths with yours. The first revision in an empty vault is 1 and its ID also identifies the document. Capture prints the revision ID. Unchanged copies reuse their parent's ID and identical siblings share an ID and first label.

```sh
dg=./target/debug/docgit
"$dg" init ./vault
base=$("$dg" capture ./vault sent.docx --new --label Sent)
left=$("$dg" capture ./vault left.docx --parent "$base" --label Alice)
right=$("$dg" capture ./vault right.docx --parent "$base" --label Bob)
"$dg" history ./vault --document "$base"
"$dg" review ./vault --base "$base" --left "$left" --right "$right" --json
"$dg" verify ./vault
"$dg" restore ./vault "$base" --out recovered.docx
cmp sent.docx recovered.docx
```

Capture stores exact bytes of regular files up to 32 MiB in an unencrypted SQLite vault. Keep it private and maintain an independent backup. Use a stable saved file. Verification checks database integrity, parent links and object hashes. Restore refuses existing destinations.

Review requires a base and two descendants (or the base itself). It reads standard transitional Word XML at word/document.xml up to 8 MiB. Only use trusted drafts. Unique unchanged paragraphs in all three copies anchor the comparison. Equal-length gaps can split into independent edits where each position matches at least one return. Other gaps can group multiple edits. Locations are one-based. Empty base arrays represent insertions before that position. Review is read-only. An empty changes array does not prove document equality.

The integration tests generate temporary packages and run separate CLI processes. No Word or LibreOffice compatibility certification. The CLI can watch a saved file for changes. Network sync is unavailable.

## Track saves from an editor

After the first capture, run the watcher on the saved document. It waits for two identical samples, then captures changes as descendants of the selected revision. Press Ctrl+C to stop. Use the most recent revision ID as the parent when restarting.

```sh
"$dg" watch ./vault sent.docx --parent "$base" --interval 1000
```

## Visual review and selective draft export

Run `python3 examples/demo.py` after building to generate a disposable sample vault, three drafts and a local report under target. Open the printed path in a browser. The report includes document text and reviewer data, so keep it private. It works offline. Choices live in the tab until saved.

For your own vault, continue with the variables above.

```sh
"$dg" review ./vault --base "$base" --left "$left" --right "$right" --html review.html
# Open review.html, select a side for each paragraph and save decisions.json.
"$dg" draft ./vault --base "$base" --left "$left" --right "$right" --decisions ~/Downloads/decisions.json --out reviewed.docx
```

The decision file contains an ordered array of base, left, right or explicitly offered combined selections and a fingerprint of the input bytes. Regenerate reports and decisions made before 0.11. Check downloaded filenames. Export rechecks the inputs, copies whole selected paragraph XML including run formatting, verifies paragraph contents and unchanged package members, then writes a new file without overwriting anything. Capture it separately if desired.

## What draft export preserves

Decisions are ordered by body changes, table cells, formatting-only body changes, replacement images and then a single web-link set when available. The engine rechecks the input fingerprint, paragraph IDs, text, tables and package hashes before publishing to a fresh path. Core and application metadata come from the base.

| Review item | Export policy |
|---|---|
| Body insertions, deletions and grouped edits | Select a complete side per group in contiguous ordinary body paragraphs with matching outer XML. Interleaved objects and ambiguous repeats can block export. |
| Possible moves | Source and destination groups sharing exact paragraph text must come from the same side. Other decisions remain independent. Edited moves and repeats may still be ambiguous. |
| Combined proposal | Two disjoint token edits with an unchanged gap can be combined on an identically styled single text run. Always inspect the proposed result. Overlap, unsupported markup and structural edits disable this choice. |
| Web links | Choose a whole set of HTTP(S) targets when relationship IDs, attributes and all other relationship XML match. The tool never fetches these links. Check destinations before use. |
| Text and formatting | A choice takes the complete paragraph, including styled runs. Explicit style-only changes can be selected separately on unchanged body text. For protected paragraphs, direct text substitutions are allowed when surrounding markup matches byte-for-byte. |
| Table cells | Choose all paragraphs in a cell together. Merge markers and dimensions must match. Coordinates count physical cells. Same-size reordering can look like edits. Nested tables, altered grids or unsupported properties can block export. |
| Images | Select the digest for a replacement PNG or JPEG already present at the same path in all three packages with unchanged relationships. All uses of that part change together. Compare pictures in the source copies before choosing. The export engine compares bytes. The desktop can preview a subset of these images. |
| Comments and tracked revisions | Read existing comment text, anchors and tracked markup in the report. Preserve unchanged parts. Edited comments and edits inside tracked paragraphs require manual reconciliation in the editor. |

Use trusted files and inspect results before use. Changed relationships or stylesheets, fields, content controls and unsupported markup may block export. The report uses conventional Word part names. It is not a rendering engine or an OOXML schema validator.

## Back up, upgrade and recover

```sh
./target/debug/docgit stats vault
./target/debug/docgit backup vault --out vault-backup
./target/debug/docgit verify vault-backup
./target/debug/docgit repack vault --out vault-upgraded
./target/debug/docgit recover vault --from vault-backup --out vault-recovered
```

Use a fresh destination on a filesystem supporting hard links for each command. Backup takes a SQLite snapshot, verifies it, and publishes a standalone vault. Store backups on a separate device. The source is never replaced. Recovery takes history from the damaged vault and substitutes a verified backup object only when its exact hash matches. This preserves healthy revisions created since backup. Missing backup objects or unreadable metadata can prevent recovery. For a lost database, work from the verified backup itself. Backups are unencrypted.

New schema 3 vaults split raw ZIP bytes at compressed member boundaries, keeping headers, directory and trailing bytes. Chunks are shared by digest and compressed when beneficial. Exact restoration never rebuilds a ZIP. Small changed chunks may use a standalone first-revision chunk as a compression dictionary. Each reference is checked and limited to one hop. Damage to a shared component can affect multiple revisions. Older schema 1 and 2 vaults remain usable in their original format. Older binaries cannot open schema 3. Repack into a separate vault to upgrade. Keep the original until restore checks pass.

## Benchmarks and validation

See [0.11 measurements](../benchmarks/local-0.11.json) and [0.8 measurements](../benchmarks/local-0.8.json). Each workload includes 100 captures, 100 byte-verified restores and 30 three-way reviews. Time includes CLI startup. The media fixture reuses an unreferenced random PNG in 100 synthetic packages. Database bytes include SQLite overhead. The timing runs were separate and results vary with system load.

| Workload | Originals | 0.8 vault | 0.11 vault | 0.8 → 0.11 median review |
|---|---:|---:|---:|---:|
| Text | 334,599 B | 364,544 B | 278,528 B | 7.69 → 7.84 ms |
| Table | 345,870 B | 499,712 B | 294,912 B | 7.93 → 8.55 ms |
| Repeated media | 108,478,699 B | 1,449,984 B | 1,359,872 B | 111.18 → 86.83 ms |

A [1,000-revision run](../benchmarks/soak-0.11.json) checked a backup, repack, history equality and every restored digest. The [corpus results](../benchmarks/corpus-0.11.json) cover 46 public [python-docx v1.2.0 fixtures](https://github.com/python-openxml/python-docx/tree/v1.2.0), not a random sample of user files. All restored and reviewed. Of 44 eligible unchanged exports, 28 contained a matching nonempty text node. All 28 controlled edits matched expected package members. Nested and irregular tables blocked two exports. Tests compare uncompressed member contents for exports and exact original bytes for restores.

Run from the project root with Python 3. The public archive is optional and is not bundled.

```sh
cargo build --release --locked
python3 examples/benchmark.py
python3 examples/soak.py 1000
python3 examples/corpus.py target/corpus/docx.tar.gz
```

The archive URL is [python-docx v1.2.0 source](https://codeload.github.com/python-openxml/python-docx/tar.gz/refs/tags/v1.2.0). The recorded archive digest is in the corpus results. The CLI tests also cover interrupted transactions, corruption recovery, older vault formats and duplicate Word paragraph IDs. This does not simulate physical disk failure.

## Editor compatibility checks

Build the debug binary and install python-docx 1.2.0 in a test environment. Run `python examples/matrix.py /path/to/soffice` for structural edits, linked moves, combined proposals, web links, merged cells, comments and images. Run `python examples/compat.py` for independent inspection or add `--office /path/to/soffice` for a LibreOffice save, reopen and PDF render. The script also merges three Writer-resaved inputs. On Windows with desktop Word and pywin32 use `python examples/compat.py --word` and observe any repair prompts. Tests use a fresh folder under target. Keep valuable files outside target. The sample checks inline formatting, an image, header, two table cells and preservation of every non-main part before editor resave. Passing a fixture does not guarantee all editor files will work.

## Desktop integration

The desktop uses `review --workspace` to request the original body, table locations, heading hints and bounded local image previews. This report contains additional private content. Regular `--json` and `--html` reports omit that context. The desktop sends decisions via `draft --stdin` with the same format as `--decisions`.

## Reading the review report

- `annotations` lists comment bodies, references, image targets and table spans by input. External targets are never fetched.
- `image_changes` and `style_changes` contain additional review choices.
- `move_group` links related choices. `combined` contains a suggested paragraph. `link_changes` contains eligible web targets.
- `possible_moves` suggests displaced unique paragraphs relative to an ordered subsequence. Multiple explanations may fit. Hints supplement the text differences.
- `words` gives equal, delete and insert runs for small single-paragraph comparisons. Larger comparisons fall back to full text.
- `draft_blocked` gives the reason a review is read-only, or null if draft export is available.
- `changes` compares body text outside tables. It includes inserted text and excludes deleted text.
- `table_changes` compares cells by one-based table, row and column. Paragraphs within each cell form a list. Different dimensions, nested tables and changed merge markers trigger manual review across all tables. Equal dimensions cannot rule out reordering.
- `formatting` contains three snapshots when selected direct properties differ. These include paragraph style and alignment, bold, italic, underline, strike, color, highlight, size and run style. Paragraph numbers include table paragraphs. Run offsets are zero-based UTF-8 byte ranges with an exclusive end. Splitting runs or inserting paragraphs can shift snapshots. Inherited styles and rendered appearance are outside scope.
- `tracked_changes` lists insertion, deletion and move markup by copy, including author and text where present. This is a markup inventory. Inspect paragraph-mark revisions, nested edits and property revisions manually.
- `changed_parts` compares uncompressed package members by path and SHA-256. Null indicates absence. Media changes identify bytes only. A difference in both copies does not imply a semantic conflict. Headers, notes, comments and relationships are compared at this level.

Review accepts at most 4,096 entries and 64 MiB of expanded package data per file. Tests use synthetic packages, including placeholder media bytes.
