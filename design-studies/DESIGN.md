# DocGit interface studies

Start with **DocGit-Studies.pdf** for 14 full-size screens, or watch **Walkthrough.mp4** for a 41-second tour. Open **DocGit.html** directly in a desktop browser to try the three layouts offline. No installation or account is needed.

This is a concept for a local document review. All six changes, people and versions are fictional. The sample works in memory. Refreshing clears your choices, and restoring a copy is simulated. No document engine, filesystem access or online services are connected.

## A one-minute test

1. Select **Quick start** at the bottom left. You have sent one report to two colleagues. Each changed a different part of the same sentence.
2. In **Survey schedule**, try Mekdes and Daniel separately. Choose **Combined** and **Keep both edits**. Check that the sentence now calls for six sites in May.
3. Choose **Monitoring period**. Both people changed the duration. No suggestion is preselected. Keep the one you prefer. Try undo.
4. Open **Layout** at the bottom center. Switch to **Margin** and then **Ledger**. Check what happens to the passage you are reading and the decisions you have made.
5. Use **Compare** to select any two copies. Open **History** to follow the two responses back to the original. Read **Preview draft** to check the result without review marks. Unresolved passages retain the original wording.

Press **T** for light or dark, **F** to focus on the page in Review and **?** for the shortcut list. Use **J** and **K** to move, **1–4** to select an available option and **Enter** to apply it. Undo with **Ctrl Z** or **⌘ Z**. The sliders icon opens reading preferences.

## Three directions

| Layout | Best suited to | Visual choices | Tradeoff |
| --- | --- | --- | --- |
| Studio | Everyday review | Cobalt, cool grey, a white or charcoal sheet, aligned list and decision panel | Three panes use width. The list recedes on smaller screens. |
| Margin | Long reports and editorial review | Pine, ivory or dark green paper, larger serif headings and borderless notes | More room to read, less overview of distant edits. |
| Ledger | Repeated changes across a short report | Clay, compact rows, fixed column headings, a contextual excerpt | The overview trades away full-page context. Read on page opens Margin. |

**Recommendation.** Start with Studio as the default. A reviewer can see where an edit occurred, why it matters and what the sentence will say before accepting it. Test whether long-form readers stay in Margin and whether Ledger helps reviewers find conflicts faster. Those are hypotheses for usability testing.

## What informed the design

These are qualitative signals from public user reports and product design references. No usability study of DocGit has been conducted.

| Observation | Design decision |
| --- | --- |
| [Acrobat users](https://acrobat.uservoice.com/forums/926812-acrobat-reader-for-windows-and-mac/suggestions/48639890-dock-floating-toolbar) described floating controls obscuring document content. | Keep the tools above the page. Dock the decision area beside the text, with a focus mode that hides it. |
| A [GitHub reviewer](https://github.com/orgs/community/discussions/4552) had trouble distinguishing changes from unchanged lines in dark mode. | Back up color with reviewer names, single and double underlines, a dotted conflict mark, numbered passages and strikethrough for replaced originals in Compare. |
| A [Sourcetree user](https://community.atlassian.com/forums/Sourcetree-questions/How-to-increase-font-size/qaq-p/2698100) reported that smaller type and tighter spacing hurt readability. | Leave the compact list optional. Let readers change document type size independently of the controls. |
| A [Draftable reviewer](https://www.g2.com/products/draftable/reviews) valued the time saved locating edits side by side. The review sample was small. | Offer a linked two-copy comparison and a direct return to the decision for that passage. |
| [Kaleidoscope](https://kaleidoscope.app/help/docs/text-comparison-views) provides multiple comparison layouts. [Linear’s redesign](https://linear.app/now/how-we-redesigned-the-linear-ui) explores visual hierarchy in a dense workspace. | Keep the sample data constant and vary the way content is arranged. Put the main action in a consistent location. |
| [Figma’s UI3 design account](https://www.figma.com/blog/our-approach-to-designing-ui3/) and [Apple’s onboarding guidance](https://developer.apple.com/design/human-interface-guidelines/onboarding) provided additional references for orientation and first use. | Keep the guide short, optional and replayable. The fictional example is visible behind it. |

## Template details

- **Type.** Geist for controls, Source Serif 4 for the report and suggested sentences, IBM Plex Mono for version numbers and reference labels. The illustration is an original generated landscape for the fictional field report. Icons use Lucide. Font and icon licenses are included in `assets/`.
- **Color.** Studio uses `#304CCA` and `#AFBEFF`, Margin uses `#00695B` and `#89E1BD`, Ledger uses `#AD4027` and `#FFAA89`. The first value is the light appearance accent and the second is its dark counterpart. Reviewer colors retain their meaning across layouts. The system appearance is the default. Layout changes load their matching accent, which can be changed in preferences.
- **Motion.** The three sheets spread to represent returned copies and come together to represent a draft. A short underline tracks the active view. Changed words and their margin rule come into focus when navigating. System reduced motion and the in-app switch disable these effects.
- **Viewport.** The main studies use 1440 × 920. On narrow screens the reading controls and review area stack. Ledger uses the page review below 921 px. The additional PNGs include laptop, tablet and phone examples.
- **Verification.** Checked in Chromium with both appearances, including layout widths from 360 to 1440 px, all six choices, preview, undo, keyboard selection, synchronized scrolling, simulated restore, settings and reset. The walkthrough uses timed interactions and a pointer overlay. Native desktop behavior, other browsers and assistive technologies remain untested.

## Reuse the templates

Edit `src/style.css` for palettes, spacing, typography and motion. Edit `src/ui.js` for the sample changes, copy and interactions. The document shell and logo are in `src/frame.html`. Run `python3 build.py` in this folder to regenerate the self-contained HTML with the bundled assets. The PDF, PNGs and movie are fixed exports.

Append a query to the file URL to start on a specific screen.

| Sample | Query |
| --- | --- |
| Quick start | `?welcome&theme=light` |
| Layout chooser | `?layouts` |
| Studio | `?layout=Studio&theme=dark` |
| Margin | `?layout=Margin&theme=light` |
| Ledger | `?layout=Ledger&theme=dark` |
| Comparison | `?view=compare` |
| History | `?view=history&theme=dark` |
| Preferences | `?settings` |
