# Current work

Phases are defined in [PLAN.md](PLAN.md). The previous queue is in Git at `d3f8931`.

## 1. Find what to measure

- [ ] Choose the document sources and note what each one over- or under-represents.
- [ ] Extend the feature count (`quire-corpus/sweep/freq.py`): values, theme fonts, sizes, languages, compatibility modes, combinations, and binary DOC.
- [ ] Rank the features and define the common set.
- [ ] Compare it with existing measurements and mark each feature measured, partly measured or unknown.
- [ ] Diagnose the 11 failures in the unseen set, retire it and collect a new one.

## 2. Go back and lay the foundation

- [x] Install Calibri and Cambria on the main Linux machine (`~/.local/share/fonts/microsoft`).
- [ ] Install them on the gate's test machine, plus any other fonts the ranked list needs.
- [ ] Pin the reference environment and test that Word's exports repeat.
- [ ] Build and validate the exact comparison tool.
- [ ] Replace the merge gate's pass rule. Don't submit layout fixes until then.
- [ ] Find Word's units and rounding for plain text, starting with 600 dpi font sizes and glyph positions.
- [ ] Review the layout architecture against those findings, record the decision and implement it.
- [ ] Recheck existing rules that depend on what changed.
- [ ] Reach zero differing pixels on plain Arial, Times New Roman and Calibri pages.

## Keep for later

- Earlier experiments are in `quire-corpus/sweep/Q*26/` and `quire-corpus/swarm/found.md`. Reuse their Word measurements where the environment is known.
- Held-back rules to revisit: 600 dpi font sizes (`QV26`) and multi-row merged cells (`QAC26/full.patch`).
- `swarm/main` has three accepted changes not yet in `main`: field code spacing, copied drawing IDs and moving table rows. Unfinished edits remain in the `QBH26` and `QBI26` worktrees.
- Dominic still needs to choose an app icon. The Apple Silicon download needs checking at the next release.
