# Current work

Phases are defined in [PLAN.md](PLAN.md). The previous queue is in Git at `d3f8931`.

## 1. Find what to measure

Done on 28 December 2026. The ranked list, common set, status of each feature and causes of the 11 failures are in [docs/features.md](docs/features.md).

## 2. Go back and lay the foundation

- [x] Install Word's common fonts on the main machine and the gate's test machine. See [REFERENCES.md](REFERENCES.md) for where they are. Still missing: DFKai-SB, and Segoe UI (left out because it would change how websites look on the desktop).
- [ ] Make layout agree with and without the real fonts. Installing them breaks 9 layout tests, or 11 with the East Asian fonts; all pass when the fonts are hidden. For example, Arial Narrow gets regular Arial's widths. Until this is fixed, the gate's test machine fails too.
- [x] Record the reference environment and test that Word's exports repeat. See [docs/reference-environment.md](docs/reference-environment.md).
- [ ] Pin it: decide on Word and Windows updates, which are still automatic, and export the 17 December references again (4 of 30 sampled had changed).
- [x] Build and validate the exact comparison tool: `tools/exact.py`.
- [ ] Replace the merge gate's pass rule. Proposal: [docs/gate-proposal.md](docs/gate-proposal.md). Don't submit layout fixes until then.
- [x] Find Word's units and rounding for plain text: [docs/research/word-text.md](docs/research/word-text.md). Left: the last letters of justified lines, a few exact heights, hinted widths.
- [ ] Decide on the architecture, record it in PLAN.md and implement it. Review: [docs/research/architecture-audit.md](docs/research/architecture-audit.md).
- [ ] Recheck existing rules that depend on what changed.
- [ ] Reach zero differing pixels on plain Arial, Times New Roman, Calibri and Aptos pages.

## Keep for later

- Leads from the 11 failures: autofit tables with a negative indent, table indents in binary DOC, page backgrounds and art borders in DOC, nested VML groups. See [docs/features.md](docs/features.md) and `quire-corpus/census/failures/`.
- One document of the retired set gets worse with the real Calibri and Cambria (error 0.0 → 5.8). It hasn't been opened.
- Earlier experiments are in `quire-corpus/sweep/Q*26/` and `quire-corpus/swarm/found.md`. Reuse their Word measurements where the environment is known.
- Held-back rules to revisit: 600 dpi font sizes (`QV26`) and multi-row merged cells (`QAC26/full.patch`).
- `swarm/main` has three accepted changes not yet in `main`: field code spacing, copied drawing IDs and moving table rows. Unfinished edits remain in the `QBH26` and `QBI26` worktrees.
- Dominic still needs to choose an app icon. The Apple Silicon download needs checking at the next release.
