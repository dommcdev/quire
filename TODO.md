# Current work

Phases are defined in [PLAN.md](PLAN.md). The previous queue is in Git at `d3f8931`.

## 1. Find what to measure

Done on 28 December 2026. The ranked list, common set, status of each feature and causes of the 11 failures are in [docs/features.md](docs/features.md).

## 2. Go back and lay the foundation

- [x] Install Word's common fonts on the main machine and the gate's test machine. See [REFERENCES.md](REFERENCES.md) for where they are. Still missing: DFKai-SB, and Segoe UI (left out because it would change how websites look on the desktop).
- [x] Record the reference environment and test that Word's exports repeat. See [docs/reference-environment.md](docs/reference-environment.md).
- [x] Turn off Word and Windows updates (`updates-off.ps1` in the lab; `updates-on.ps1` undoes it).
- [x] Export the 1,730 LibreOffice references of 17 December again, keeping the old copies. 87 had changed.
- [ ] Check whether the 904 web references change when documents with missing fonts get their own Word session.
- [x] Build and validate the exact comparison tool: `tools/exact.py`.
- [x] Build the new merge gate: [docs/gate.md](docs/gate.md).
- [x] Review it and switch over: `tools/gate.py submit` replaces `swarm.py submit`.
- [x] Find Word's units and rounding for plain text: [docs/research/word-text.md](docs/research/word-text.md). Left: about 1–3% of justified lines and a few line heights are one dot off; scaled text and other scripts. Page breaks, column edges, underlines, highlights and letter spacing are now measured too.
- [ ] Rebuild how text is measured and placed, as decided in [PLAN.md](PLAN.md):
  - [x] Fonts: same layout with real fonts and substitutes, wherever there is data. What isn't covered is in [docs/features.md](docs/features.md#font-data).
    - [ ] Data for equations without Cambria Math, for Thai, and for letters Word takes from another font.
    - [ ] Kerning stops where the language changes. Double underlines are up to 0.7 pt from Word's.
  - [ ] Precision: line measurements as fine as Word's.
  - [ ] Placement: one printer-dot step shared by the PDF and the screen. The rules are in `crates/quire-place` and checked against Word; wiring follows [docs/research/placement-plan.md](docs/research/placement-plan.md). Steps 1 to 4 are done: the PDF is on the grid, and the four plain pages match Word pixel for pixel. Next: the cursor, selection and screen letters (step 5), after the Rune update.
  - [ ] Pages and tables: same units.
- [ ] Recheck old rules that may only hide the errors fixed above.
- [ ] Reach zero differing pixels on plain Arial, Times New Roman, Calibri and Aptos pages.

## Keep for later

- Leads from the 11 failures: autofit tables with a negative indent, table indents in binary DOC, page backgrounds and art borders in DOC, nested VML groups. See [docs/features.md](docs/features.md) and `quire-corpus/census/failures/`.
- One document of the retired set gets worse with the real Calibri and Cambria (error 0.0 → 5.8). It hasn't been opened.
- Earlier experiments are in `quire-corpus/sweep/Q*26/` and `quire-corpus/swarm/found.md`. Reuse their Word measurements where the environment is known.
- Held-back rules to revisit: 600 dpi font sizes (`QV26`) and multi-row merged cells (`QAC26/full.patch`).
- Menu shortcuts almost touch the menu's right edge since the Rune update of 29 December 2026. The spacing is inside Rune's menu.
- The Rune update wasn't run on macOS or in a real Wayland window.
- Unfinished edits remain in the `QBH26` and `QBI26` worktrees.
- Dominic still needs to choose an app icon. The Apple Silicon download needs checking at the next release.
