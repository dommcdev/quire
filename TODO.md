# Next two days

**Starting point · 25 December 2026:** `de73601` → `11bec31`, 19 merged layout fixes. On the same 26 saved suites, matches went from **4,571 to 9,479 of 10,617** scorable cases (4,913 gained, 5 lost). These suites target the rules we worked on. The hidden web pass count stayed at **146/171**. The fresh sample stayed at **108/119**, with 118 correct page counts; Word could not print one of the 120 files. The next question is which remaining rules explain that gap.

Read [PLAN.md](PLAN.md) and [REFERENCES.md](REFERENCES.md) before taking a task. One agent per unchecked item, one worktree per agent. Start with A. With limited tokens, do B next. With more capacity, run B–D in parallel. Keep one coordinator responsible for updating this file.

## Day 1 · Establish trustworthy measurements

- [x] **A · Reproduce the starting point.** All six lab tests passed. `sweep/reproduction-20261225.txt` in the local corpus records both build IDs, the 26 suites, the same 4,913 gains and five losses, and the `49876e0` swarm summary (3,219/3,326). From a Quire checkout:

  ```sh
  S="$HOME/dev/projects/quire-corpus/sweep"
  (cd "$S" && venv/bin/python -W ignore -m unittest test_sweep)
  "$S/venv/bin/python" -W ignore "$S/ledger.py" \
    --before "$S/baselines/de73601-cli" --after "$S/baselines/11bec31-cli"
  python3 tools/swarm.py summary
  ```

  Save the report with the build IDs and suite list. Verify stored references before explaining any change in the denominator. The CLI snapshots and Word PDFs are local lab data.

- [x] **B · Explain the five lost cases.** PDF traces recovered repeated overlapping letters omitted by structured extraction in four binary DOC cases. Corrected scores: **4,575 → 9,487 / 10,617**, 4,913 gains and one loss. `pilot-table-15` case 154 still shifts the `j` in `just` −0.811 pt in an isolated justified paragraph. Investigate font substitution and tracking separately. See local `swarm/probes/QB26/README.md` for both ledgers, crops and minimal examples. All 25 combined lab tests passed after B–D.

- [x] **C · Make observations reproducible.** The local sweep cache now keys on environment and generation metadata. All 415 legacy PDFs remain unchanged, with unknown provenance marked. Two independent mode 15 `simple.py` runs (seed 26) matched 50/50, including glyph origins and 144 dpi pixels. Cache replay was byte-identical; seed and DOC conversion changes invalidated reuse. See `sweep/environment-controls/QC26/`. Printer metadata covers Windows defaults; Word session overrides remain unverified.

- [x] **D · Automate formula selection.** Only `sum ≤ 1024 × width + 2` survived the tested integer formulas. Arial and Times New Roman fit 368/368, held-out Verdana 184/184 and unfamiliar sizes 360/360. `11bec31` retains 144/144 thresholds and 480/480 fractional cases. See local `sweep/QD26/README.md` and `gen/latin_separate.py` (seed 26). Other scripts, kerning and compatibility modes remain unverified.

## Day 2 · Test rules that interact

- [x] **E · Table widths.** Gate merged `8bd0510` as `a4aecb9`. Autofit reserves separated strokes for both word and line widths. At zero spacing margins overlap up to half a stroke; at one twip they separate. `sweep/QE26/stroke.py` seed 1: 28 → 432/432 in each of modes 14 and 15. `narrow.py`: 318 → 425/480, held-out four-column grid (seed 7, `hold=yes`) 290 → 404/480. `cell-spacing-14` 363 → 391/400; `fixed-15` unchanged 448/450. No losses. `pilot-table-15` remains 186/500: four break failures now show vertical drift. Investigate fixed spans and paragraph spacing separately.
- [x] **F · Page composition.** Gate merged `038776b` as `52aa3a7`. Corrected `keepNext` before forced column breaks, widow handling and exact line precision. `sweep/QF26/forced.py` seed 26, modes 11/14/15 at ±1 twip: 1,140 → 1,296/1,296. `mix.py` seed 126: 669 → 1,080/1,080; held-out seed 226: 782 → 1,260/1,260. Split rows and footnotes stayed perfect. `pilot-page-15` contains no forced column breaks and stayed at 268/500.
- [x] **G · Font fallback.** Gate merged `b7f6072` as `00aa57c`. Use Cambria line metrics for Greek and Cyrillic letters Word takes from Cambria. `sweep/QG26/fallback.py`, mode 15, seed 26: 156 → 366/400 at both sizes, held-out families 72 → 136/160, no losses. All four styles and repeat PDF faces checked. Native widths still explain 34 failures; symbol widths unchanged.
- [x] **H · Blind evaluation and review.** Frozen `52aa3a7` vs `11bec31` with corrected extraction: 9,487 → 9,515/10,617 (28 gains, zero losses) on the same 26 suites. Blind: 108/119 pass, 118/119 page counts, 1.5076% mean ink error in both builds, zero individual changes; one of 120 unprintable in Word. All 27 public fixtures matched page counts and round-tripped at 0.000%. In a nine-table crop at 192 dpi, over 99.9% of dark pixels had a counterpart within two pixels in both directions; rasterization still differs. Fast-profile 208-page relayout took 7.34 ms under load, above the 1–4 ms goal. See `sweep/QH26/` for frozen builds and results.
- [x] **I · Raster picture crops.** Gate merged `98fce63` as `e407cff`. Word rounds the origin and retained size separately, clamping the origin to keep the crop inside the bitmap. Shared screen/PDF rule: 381 → 507/507 source rectangles, including 171 → 180/180 held-out 57×34 images. Screen colour transition moved from x=1544 to 1548 (expected 1548.31). All five probes round-tripped. See `sweep/QI26/crops.py` (seed 26) and `measure.py`.
- [x] **J · Typing latency.** Gate merged `640bdb4` as `057e14f`. Reuse resolved paragraph properties for list labels. `sweep/QJ26/typing.rs` and `compare.py`: eight alternating release runs per build, 984 edits each across the start, middle and end of 208 pages. Median 1.700 → 1.559 ms, p95 1.738 → 1.595 ms. One paragraph shaped per edit, zero changes in the gate corpus. Includes editing, layout and dropping the old layout; excludes UI and paint.

- [x] **K · Picture rotation.** Gate merged `4de549b` as `569f3e0`. Drag the handle, Shift-drag in 15° steps, or use Angle and Rotate 90° in Image options. An edited −30.5° cropped picture had an 84 px vertical bounds discrepancy between Word and Quire at 72 dpi; reserving space for the corners reduced it to zero. Six other angles agreed within 1 px. See `sweep/QK26/` for scripts and renders. Legacy VML and missing media have no rotation control.
- [x] **L · Read-only version previews.** Gate merged `067c7bb` as `2e17d53`. The right panel selects saved versions, with Page Up/Down navigation and confirmed restore. Opening a copy and restoring now protect unsaved work. Checked 640×480 and 1280×860, a two-page version, rotated artwork and unchanged disk bytes after restore. Ten app tests and the media isolation test passed. See `sweep/QL26/`.
- [x] **M · Select all matching text.** Gate merged `c409f67` as `62c9440`. Match resolved character formatting within the current story, excluding embedded objects. Verified highlighting, two disjoint bold passages italicized and undone together, Escape, Unicode, copy, replacement and paragraph edits. Three focused tests and 40 model tests passed. See `sweep/QM26/steps.png`. Replacement inserts once at the first match.
- [x] **N · Mixed-size justification.** Gate merged `7545c3f` as `9b35359`. Mode 15 spaces shrink proportionally and grow proportionally to 150%, then share extra width equally. `sweep/QN26/mixed_spaces.py` and `controls.py`: 283 → 486/486, held-out 50 → 144/144 and boundary 127 → 405/405. Modes 11/14 stable at 324/324. Recovered B's case 154 (−0.811 → +0.122 pt) without changing tracking or fonts. Pilots: table 190, page 282, paragraph 431. Total **9,547/10,617**, 60 gains and no losses vs `11bec31`. Blind 108/119, pages 118/119; one ink score worsened 0.009 percentage points, mean 1.50760 → 1.50767%. All 27 public fixtures retained page counts and 0.000% round-trip difference.
- [x] **O · Fractional table columns.** Gate merged `5cb44b5` as `39029e1`. Simple fixed columns round to twips and share the remainder from the first column. Expanded percentage shares round to 1/5000 first. `sweep/QO26/boundary.py` seeds 26/126: 216 → 432/432 and 144 → 360/360. `unequal.py` seed 226: 213 → 431/432 in each of modes 14 and 15 (case 328 remains). All three percentage suites passed 432/432 each. `fixed-15` 448 → 450/450, total **9,549/10,617**, 62 gains and no losses vs `11bec31`. Blind 108/119, pages 118/119, mean 1.50766%. Spans and separated cells retain their previous rules.
- [ ] **P · Scaled text.** Check line breaks at fractional widths independently of Word PDF positioning drift. `sweep/QP26/scaled.py` seeds 26 and 126.
- [ ] **Q · Fraction glyphs.** Measure widths for ⅐, ⅑ and ⅒ when Word retains the original font. Compare against `math-text-15` and check glyph appearance.

## Handoff for each task

Give the agent its task letter, ID and worktree. Ask for one measured rule or falsified hypothesis, the generator and seed, before/after counts, held-out evidence, remaining exceptions and the gate result. Keep 300–500 cases per rule. Submit a general fix only after a focused Rust regression test and the checks in [REFERENCES.md](REFERENCES.md). If blocked, preserve the evidence so another session can resume.

## Other pending work

- [ ] Dominic chooses an icon from the 20 local concepts. Refine the selected design at small sizes before adding Linux and macOS artwork.
- [ ] On the next approved version tag, verify both downloads, Finder launch, opening a DOCX, saving and PDF export on Apple Silicon. Check that `nightly` still contains only Linux. Decide whether to add Developer ID signing and notarization.
- [ ] Reconcile the gate branch with `origin/main` (`be2ee47` changed `AGENTS.md`, a path the gate forbids in submissions). The gate accepted the changes locally; automatic publication was rejected as non-fast-forward. Do not force push.
