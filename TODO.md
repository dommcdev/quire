# Next two days

**Starting point · 25 December 2026:** `de73601` → `11bec31`, 19 merged layout fixes. On the same 26 saved suites, matches went from **4,571 to 9,479 of 10,617** scorable cases (4,913 gained, 5 lost). These suites target the rules we worked on. The hidden web pass count stayed at **146/171**. The fresh sample stayed at **108/119**, with 118 correct page counts; Word could not print one of the 120 files. The next question is which remaining rules explain that gap.

Read [PLAN.md](PLAN.md) and [references.md](references.md) before taking a task. One agent per unchecked item, one worktree per agent. Start with A. With limited tokens, do B next. With more capacity, run B–D in parallel. Keep one coordinator responsible for updating this file.

## Day 1 · Establish trustworthy measurements

- [ ] **A · Reproduce the starting point.** From a Quire checkout:

  ```sh
  S="$HOME/dev/projects/quire-corpus/sweep"
  (cd "$S" && venv/bin/python -W ignore -m unittest test_sweep)
  "$S/venv/bin/python" -W ignore "$S/ledger.py" \
    --before "$S/baselines/de73601-cli" --after "$S/baselines/11bec31-cli"
  python3 tools/swarm.py summary
  ```

  Save the report with the build IDs and suite list. Verify stored references before explaining any change in the denominator. The CLI snapshots and Word PDFs are local lab data.

- [ ] **B · Explain the five lost cases.** Copy `regress/binary-spacing-11` cases `20, 21, 48, 49` and `regress/pilot-table-15` case `154` to scratch space with all companion files. Compare raw PDF glyph origins and raster crops with the extracted text. Overlapping glyphs are a suspected source of false failures. The table includes Constantia, 110% width and 0.5 pt tracking. Deliver a minimal reproduction for each distinct cause. Test the comparator with both real mismatches and false positives before rescoring both builds. Keep the old results.

- [ ] **C · Make observations reproducible.** Record Word version, Windows build, locale, printer, font inventory, template defaults, generator revision, seed and options. Add an environment identifier to new cache keys. Preserve old references with unknown metadata labeled explicitly. Repeat a 50-case control twice and demonstrate cache reuse and invalidation.

- [ ] **D · Automate formula selection.** Start with `boundary.py`, `gen/wrap_threshold.py` and `gen/latin_precision.py`. Compare exact advance sums, per-glyph rounding, final rounding and a bounded tolerance using integer units. Fit on two fonts, predict the third, then test unfamiliar sizes. Report all candidate formulas still consistent with the measurements and generate one experiment that separates them. The existing 144 thresholds and 480 fractional cases must continue to pass.

## Day 2 · Test rules that interact

- [ ] **E · Table widths.** Start with `pilot-table-15` (186/500). Separate width errors from vertical drift. Cross `tblW`/`tcW`, grid spans, omitted widths, autofit, cell padding and separated borders. Minimize the largest cluster and test its rule at neighboring twips. Include a held-out mixed grid and recheck `fixed-15` and `cell-spacing-14`.
- [ ] **F · Page composition.** Start with `pilot-page-15` (268/500). Isolate the first overflowing line. Pick one: `keepNext` across a forced column break, note continuation spacing, or mode 15 header/footer clipping. Use exact-height fills, check one twip either side and validate in modes 11, 14 and 15. Recheck split rows and notes.
- [ ] **G · Font fallback.** Use `gen/fontscan.py`, `fontsources.py` and `fontreport.py`. Separate native Greek letters and Cyrillic exceptions from fallback; compare actual PDF faces, all four styles and a second render after any font download. Hold out whole families. Check symbol widths separately from line height. Avoid changing unrelated scripts.
- [ ] **H · Blind evaluation and review.** Freeze the new binary. Run the ledger against `11bec31` and compare the same 119 printable files with `blind-202512/11bec31.json` using `python3 -I` and `web-tools/measure.py`. Report paired gains/losses, mean ink error, pass counts and page counts. Check round trips, screen/PDF agreement and `quire-cli bench`. If the blind result stays flat, prioritize unmeasured drawing and import behavior before expanding the same sweeps.

## Handoff for each task

Give the agent its task letter, ID and worktree. Ask for one measured rule or falsified hypothesis, the generator and seed, before/after counts, held-out evidence, remaining exceptions and the gate result. Keep 300–500 cases per rule. Submit a general fix only after a focused Rust regression test and the checks in [references.md](references.md). If blocked, preserve the evidence so another session can resume.

## Other pending work

- [ ] Dominic chooses an icon from the 20 local concepts. Refine the selected design at small sizes before adding Linux and macOS artwork.
- [ ] On the next approved version tag, verify both downloads, Finder launch, opening a DOCX, saving and PDF export on Apple Silicon. Check that `nightly` still contains only Linux. Decide whether to add Developer ID signing and notarization.
- [ ] UI follow-ups: image rotation, select matching text, and read-only version previews. Check current behavior against Google Docs before implementing.
