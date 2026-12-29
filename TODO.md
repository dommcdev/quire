# Current work

Phases are defined in [PLAN.md](PLAN.md). The previous queue is in Git at `d3f8931`.

## 1. Find what to measure

Done on 28 December 2026. The ranked list, common set, status of each feature and causes of the 11 failures are in [docs/features.md](docs/features.md).

## 2. Go back and lay the foundation

- [x] Install Calibri and Cambria on the main Linux machine (`~/.local/share/fonts/microsoft`).
- [ ] Install them on the gate's test machine. On both machines, add the other common fonts from [docs/features.md](docs/features.md): Aptos (Word's default for new documents), Arial Narrow, Tahoma, Symbol, Wingdings and the main East Asian fonts.
- [ ] Pin the reference environment and test that Word's exports repeat.
- [ ] Build and validate the exact comparison tool.
- [ ] Replace the merge gate's pass rule. Don't submit layout fixes until then.
- [ ] Find Word's units and rounding for plain text, starting with 600 dpi font sizes and glyph positions.
- [ ] Review the layout architecture against those findings, record the decision and implement it.
- [ ] Recheck existing rules that depend on what changed.
- [ ] Reach zero differing pixels on plain Arial, Times New Roman and Calibri pages.

## Keep for later

- Leads from the 11 failures: autofit tables with a negative indent, table indents in binary DOC, page backgrounds and art borders in DOC, nested VML groups. See [docs/features.md](docs/features.md) and `quire-corpus/census/failures/`.
- One document of the retired set gets worse with the real Calibri and Cambria (error 0.0 → 5.8). It hasn't been opened.
- Earlier experiments are in `quire-corpus/sweep/Q*26/` and `quire-corpus/swarm/found.md`. Reuse their Word measurements where the environment is known.
- Held-back rules to revisit: 600 dpi font sizes (`QV26`) and multi-row merged cells (`QAC26/full.patch`).
- `swarm/main` has three accepted changes not yet in `main`: field code spacing, copied drawing IDs and moving table rows. Unfinished edits remain in the `QBH26` and `QBI26` worktrees.
- Dominic still needs to choose an app icon. The Apple Silicon download needs checking at the next release.
