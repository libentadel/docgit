# DocGit Desktop 0.12

Run **DocGit** from the application menu after installation, or open the executable named **DocGit** in the unpacked Linux folder. Keep the lowercase Rust engine `docgit` and `docgit.rcc` alongside it. The Linux build uses system Qt 6 WebEngine Widgets, Qt WebChannel, Qt SVG and SQLite. Use a compatible system or rebuild from source.

## First review

Select **Try the sample** to explore a temporary vault containing three actual DOCX files. Combine the site count and month, then work through the other passages. A separate exported file remains available after the practice vault closes. Practice choices are temporary.

1. Select **Create vault** and choose a private directory. An existing vault opens with **Open vault**. A vault is an unencrypted SQLite database named `vault.sqlite`. Back it up independently.
2. Select **New document** to capture a saved DOCX up to 32 MiB. Give the revision an optional label. Under the same original, use **Add copy** for each returned file. To branch from a later revision, use that row's **Add copy**.
3. Choose the original and two descendants. For one return, set Copy B to the original. Select **Review**. Identical copies under the same parent reuse the first capture.
4. Pick a version to see it on the page. Apply the choice to include it in the draft. Linked moves update as a group. **Compare** shows two copies with synchronized scrolling. **History** shows the selected review, with parent IDs on saved copies. The library lists the full history.
5. Select **Preview draft** to read your choices. Unresolved edits use the original wording. **Export DOCX** becomes available after every eligible choice has been applied. The Rust engine rechecks the review fingerprint and output before writing a fresh file. Capture the result separately to add it to history.
6. In the library, **Restore** writes a byte-exact copy of the indicated revision. **Verify vault** checks history and object integrity. **Back up vault** creates a verified snapshot in a separate folder. Choose fresh names for all output files.

**Layout** switches between Studio, Margin and Ledger. Use **T** for appearance, **F** for focus, **J/K** to navigate, **1–4** to select, **Enter** to apply and **Ctrl Z** to undo a decision. Press **?** for shortcuts. **Quick start** replays the guide. Reading preferences include system theme, document size, density and reduced motion.

## Data and limits

The reader shows extracted text, tables as labeled cells, selected heading styles and supported images. It does not reproduce Word pagination. It can show internal PNG/JPEG images with stable body anchors and eligible image replacements. Image previews are limited to 4 MiB per image and 8 MiB per review. Check omitted pictures, comments, tracked changes, links and page layout in the source files. **Review details** shows the engine's warnings and the reason for a read-only review. Only review trusted documents.

Personal choices are saved in local Qt settings under the exact input fingerprint. Selecting the same three copies in the same order resumes them. These settings include the most recent vault path and reading preferences. They are separate from vault backups. On Linux the default settings file is `~/.config/DocGit/DocGit.conf`. The app does not upload files or use a server. Review limitations and CLI operations are documented in the project README.

## Build from source

Install a current Rust toolchain, Python 3, a C++17 compiler, make, qmake6, Qt 6 development files for Widgets, WebEngine, WebChannel and SVG, and SQLite development files. Run from the repository root.

```sh
python3 desktop/build.py
./target/desktop/DocGit
python3 desktop/package.py --install
```

Packaging without `--install` writes a Linux archive in `target`. The optional per-user installer places the release in `~/.local/lib/docgit` and adds an application menu entry in the user's XDG applications directory. Building uses the bundled design assets, so retain `design-studies/assets` and `design-studies/src/style.css` in the source checkout.

## Automated checks

```sh
cargo test --locked
python3 desktop/build.py --test
python3 desktop/test_desktop.py
```

The separate integration build drives the real Qt page and release engine using a temporary profile. Native picker results are supplied by the test build. Screenshots and disposable vaults stay under `target/desktop-check-*`. Production builds exclude the test driver.
