# Current work

Phases are defined in [PLAN.md](PLAN.md). The previous queue is in Git at `d3f8931`.

## 1. Find what to measure

Done on 28 December 2026. The ranked list, common set, status of each feature and causes of the 11 failures are in [docs/features.md](docs/features.md).

## 2. Go back and lay the foundation

- [x] Install Word's common fonts on the main machine and the gate's test machine. See [REFERENCES.md](REFERENCES.md) for where they are. Still missing: DFKai-SB, and Segoe UI (left out because it would change how websites look on the desktop).
- [x] Record the reference environment and test that Word's exports repeat. See [docs/reference-environment.md](docs/reference-environment.md).
- [x] Turn off Word and Windows updates (`updates-off.ps1` in the lab; `updates-on.ps1` undoes it).
- [ ] Export the 1,730 LibreOffice references of 17 December again, keeping the old copies. Word updated itself on 23 December, so they came from an older version.
- [x] Build and validate the exact comparison tool: `tools/exact.py`.
- [ ] Build the new merge gate from [docs/gate-proposal.md](docs/gate-proposal.md), as approved. Don't submit layout fixes until then.
- [x] Find Word's units and rounding for plain text: [docs/research/word-text.md](docs/research/word-text.md). Left: about 1–3% of justified lines and a few line heights are one dot off; letter spacing, scaled text and other scripts.
- [ ] Rebuild how text is measured and placed, as decided in [PLAN.md](PLAN.md):
  - [x] Fonts: same layout with real fonts and substitutes, wherever there is data. What isn't covered is in [docs/features.md](docs/features.md#font-data).
    - [ ] Data for equations without Cambria Math, for Thai, and for letters Word takes from another font.
    - [ ] Kerning stops where the language changes. Double and wavy underlines are placed by the wrong rule.
  - [ ] Precision: line measurements as fine as Word's.
  - [ ] Placement: one printer-dot step shared by the PDF and the screen. The rules are in `crates/quire-place` and checked against Word; wiring follows [docs/research/placement-plan.md](docs/research/placement-plan.md).
  - [ ] Pages and tables: same units.
- [ ] Recheck old rules that may only hide the errors fixed above.
- [ ] Reach zero differing pixels on plain Arial, Times New Roman, Calibri and Aptos pages.

## Keep for later

- Leads from the 11 failures: autofit tables with a negative indent, table indents in binary DOC, page backgrounds and art borders in DOC, nested VML groups. See [docs/features.md](docs/features.md) and `quire-corpus/census/failures/`.
- One document of the retired set gets worse with the real Calibri and Cambria (error 0.0 → 5.8). It hasn't been opened.
- Earlier experiments are in `quire-corpus/sweep/Q*26/` and `quire-corpus/swarm/found.md`. Reuse their Word measurements where the environment is known.
- Held-back rules to revisit: 600 dpi font sizes (`QV26`) and multi-row merged cells (`QAC26/full.patch`).
- `swarm/main` has three accepted changes not yet in `main`: field code spacing, copied drawing IDs and moving table rows. Unfinished edits remain in the `QBH26` and `QBI26` worktrees.
- Dominic still needs to choose an app icon. The Apple Silicon download needs checking at the next release.
