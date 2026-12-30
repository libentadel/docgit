# DocGit

**Local version control for Word documents.** Save the copy you sent out, compare what came back, and choose which edits belong in a new DOCX. DocGit keeps each captured file in a local vault so you can restore the exact original later.

[Desktop guide](desktop/README.md) · [CLI reference](docs/cli.md) · [Export limits](docs/cli.md#what-draft-export-preserves) · [Benchmarks](docs/cli.md#benchmarks-and-validation)

![DocGit Studio showing two reviewers' changes to the same sentence and a combined suggestion](docs/screenshots/studio.png)

## How a review works

Imagine your report says **“Visit four sites in March.”** One reviewer changes *four* to *six*. Another changes *March* to *May*. DocGit can suggest **“Visit six sites in May.”** If both reviewers change the same number to different values, you decide which one to keep.

1. **Capture** the original DOCX. Add each returned copy under the revision it came from.
2. **Compare** copies side by side or review each change in context. Switch layouts without losing your decisions.
3. **Choose** the original, either proposal or a combined suggestion when one is available.
4. **Preview and export** a separate DOCX. If the structure prevents a reliable export, DocGit explains why the review is read-only.
5. **Restore** any captured revision to a fresh file. Verify the vault or back it up to a separate folder.

## Run the Linux desktop app

DocGit 0.12 uses a Rust engine, SQLite and Qt 6 WebEngine. You need a current stable Rust toolchain with Cargo, SQLite development files, Python 3, a C++17 compiler, Make, qmake6 and Qt 6 development files for Widgets, WebEngine, WebChannel and SVG.

```sh
git clone https://github.com/libentadel/docgit.git
cd docgit
python3 desktop/build.py
./target/desktop/DocGit
```

Select **Try the sample** to work through six changes in an illustrated field report. The practice vault is temporary. You can export a real DOCX from it.

To add DocGit to your Linux applications menu, run `python3 desktop/package.py --install` after building. To create an archive without installing, run `python3 desktop/package.py`.

### Three ways to review

| Layout | Use it when you want to… |
| --- | --- |
| [Studio](docs/screenshots/studio.png) | See the change list, document and decision panel together. |
| [Margin](docs/screenshots/margin.png) | Read a longer report with suggestions beside the page. |
| [Ledger](docs/screenshots/ledger.png) | Scan proposed edits in a table and focus on conflicts. |

Press **T** to switch themes, **J / K** to navigate changes and **?** to see shortcuts. Open [History](docs/screenshots/history.png) to see how the selected copies relate to the original.

## Try the command line

The CLI requires Rust, Cargo and SQLite development files. From the project root, create an isolated example with Python 3.

```sh
cargo build --locked
python3 examples/demo.py
```

Open the printed HTML path in your browser. The example creates three documents, a vault and an offline report under `target/`. The [CLI guide](docs/cli.md) covers real files, automatic tracking with `watch`, draft export, backups and recovery.

## Data and compatibility

- **Local storage.** The app works offline after the build. Vaults, backups and exported reports are unencrypted. Keep them private and maintain an independent backup. Review decisions live in local desktop settings, separate from vault backups.
- **Exact restoration.** Captures store the original bytes of files up to 32 MiB. The engine checks stored content against SHA-256 digests. Restore and draft export refuse to overwrite existing files.
- **Selective DOCX export.** Supported changes include paragraphs, table cells, direct formatting, eligible image replacements and web links. Complex layouts, changed relationships or tracked revisions can require manual review.
- **Reading view.** The desktop shows a simplified document layout. Check final formatting and pagination in your editor. Word and LibreOffice compatibility testing remains incomplete. Use trusted inputs.

## Development

```sh
cargo fmt --check
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
python3 desktop/build.py --test
python3 desktop/test_desktop.py
```

The [Rust engine](src/) handles snapshots, comparisons and verified exports. The [desktop app](desktop/) uses a native Qt window and a local process connection to the engine. The [design studies](design-studies/DESIGN.md) include the earlier interactive prototype and the shared visual assets.
