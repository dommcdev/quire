# Current work

Phases are defined in [PLAN.md](PLAN.md). The previous queue is in Git at `d3f8931`.

## 1. Find what to measure

Done on 28 December 2026. The ranked list, common set, status of each feature and causes of the 11 failures are in [docs/features.md](docs/features.md).

## 2. Go back and lay the foundation

- [x] Install Word's common fonts on the main machine and the gate's test machine. See [REFERENCES.md](REFERENCES.md) for where they are. Still missing: DFKai-SB, and Segoe UI (left out because it would change how websites look on the desktop).
- [x] Record the reference environment and test that Word's exports repeat. See [docs/reference-environment.md](docs/reference-environment.md).
- [x] Turn off Word and Windows updates (`updates-off.ps1` in the lab; `updates-on.ps1` undoes it).
- [x] Export the 1,730 LibreOffice references of 17 December again, keeping the old copies. 87 had changed.
- [x] Print the 904 web references again: 46 replaced and 12 more unusable on 30 December 2026. See [docs/reference-environment.md](docs/reference-environment.md).
- [x] Build and validate the exact comparison tool: `tools/exact.py`.
- [x] Build the new merge gate: [docs/gate.md](docs/gate.md).
- [x] Review it and switch over: `tools/gate.py submit` replaces `swarm.py submit`.
- [x] Find Word's units and rounding for plain text: [docs/research/word-text.md](docs/research/word-text.md). Left: about 1–3% of justified lines and a few line heights are one dot off; scaled text and other scripts. Page breaks, column edges, underlines, highlights and letter spacing are now measured too.
- [ ] Rebuild how text is measured and placed, as decided in [PLAN.md](PLAN.md):
  - [x] Fonts: same layout with real fonts and substitutes, wherever there is data. What isn't covered is in [docs/features.md](docs/features.md#font-data).
    - [ ] Data for equations without Cambria Math, for Thai, and for letters Word takes from another font.
    - [ ] Kerning stops where the language changes. Double underlines are up to 0.7 pt from Word's.
  - [x] Precision: line measurements as fine as Word's.
  - [ ] Placement: one printer-dot step shared by the PDF and the screen. Done in both. Page ends and tables are in the same units.
  - [x] Pages and tables: same units.
- [x] Recheck old rules that may only hide the errors fixed above. What's in doubt is in [docs/research/placement-plan.md](docs/research/placement-plan.md#old-tolerances).
- [x] Reach zero differing pixels on plain Arial, Times New Roman, Calibri and Aptos pages. Done on 29 December 2026: 24 new documents, 62 pages, exact at 150 and 600 dpi through `quire-cli pdf`.

## Keep for later

- Saving a DOCX still takes links and references apart that go on past a paragraph. `docx/stretch.rs` stops counting there.
- The result of a field Quire works out (`PAGE`, `SEQ`, `PAGEREF`, plain `REF`) is still one object, so nothing can be typed inside it, and formatting applies to all of it.
- Rare losses once a header or footer is edited (the body has them on every save): `w:displacedByCustomXml`, bookmarks that end between a table and a paragraph, `w:cr` (saved as `w:br`), the row and cell properties of a few tables and fractions in line spacing. A tracked change on a tracked paragraph mark (`tdf123460`) changes on every save.
- Colours the user picks are always plain RGB: there are no theme colours to pick from. Quire's own tints and shades are one unit off Word's for over half of the tinted colours, so a colour is saved with the value its file had.
- Pasting into another document: section breaks don't come along (Word brings them with their headers). A built-in style the document doesn't list comes with the source's look, where Word uses its own. A theme colour's saved value stays the source's until Word opens the file. Word also adds 10 pt after pasted list items.
- Once a document is edited: moved text (`w:moveFrom`, `w:moveTo`) is saved as deleted and inserted, `thaiDistribute` alignment as left, and the paper code of `w:pgSz` is lost. A tracked change inside a field's code stays when all changes are accepted or rejected.
- Dash-dot and other rare underlines, about 170 decorative borders and rare page number formats are kept, but drawn as the nearest kind Quire has. Binary DOC still turns them into that kind.
- A date control bound to a document property and set in another language shows its stored date, as Quire can't write the names of months and days in it.
- Text one person inserted and another deleted keeps only one of the two changes. A bookmark over table columns loses its `w:colFirst` and `w:colLast`.
- MuPDF sometimes hints a TrueType glyph differently in two PDFs with the same outlines, places and lines, so `tools/exact.py` finds pixels in 25 of 630 underline cases. Poppler draws 23 of them alike. Compare with a second renderer before calling such a page wrong.
- Leads from the 11 failures: autofit tables with a negative indent, table indents in binary DOC, page backgrounds and art borders in DOC, nested VML groups. See [docs/features.md](docs/features.md) and `quire-corpus/census/failures/`.
- One document of the retired set gets worse with the real Calibri and Cambria (error 0.0 → 5.8). It hasn't been opened.
- Earlier experiments are in `quire-corpus/sweep/Q*26/` and `quire-corpus/swarm/found.md`. Reuse their Word measurements where the environment is known.
- Held-back rules to revisit: 600 dpi font sizes (`QV26`) and multi-row merged cells (`QAC26/full.patch`).
- Menu shortcuts almost touch the menu's right edge since the Rune update of 29 December 2026. The spacing is inside Rune's menu.
- The Rune update wasn't run on macOS or in a real Wayland window.
- Unfinished edits remain in the `QBH26` and `QBI26` worktrees.
- Dominic still needs to choose an app icon. The Apple Silicon download needs checking at the next release.
