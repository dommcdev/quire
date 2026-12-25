# Word-compatibility swarm: what we did, what worked, what to change

Notes from running many AI agents in parallel to make Quire's rendering match Microsoft Word
(December 2026, two rounds, v0.5.1 → v0.6.0). Read this before running another round.

The agent briefs used are in [`swarm/FIX.md`](swarm/FIX.md) and [`swarm/DIAGNOSE.md`](swarm/DIAGNOSE.md).
The tool is [`tools/swarm.py`](../tools/swarm.py) (`--help` lists its commands).

## Results

| | Documents OK (≤ 3% ink error) | Mean error |
|---|---|---|
| Before (v0.5.1 era, after earlier ad-hoc agent work) | 1,472 / 2,422 | 11.7% |
| After round 1 (diagnosis + 12 fixers, about 2½ hours) | 1,645 | 8.4% |
| After round 2 (more diagnosis + Neon/Astra fixers, quota-limited) | 1,784 | 5.9% |

Round 1 made about 70 documents OK per hour, against about 24 per hour for the earlier
one-agent-per-document approach. All 411 workspace tests passed and open/layout speed was unchanged.

## Compared with LibreOffice and ONLYOFFICE

23 December 2026, on the 1,798 `lo/` fixtures, all scored against the same Word PDFs:

| | OK (≤ 3%) | Mean error | Median error | Right page count | Hidden files OK |
|---|---|---|---|---|---|
| Quire 0.7.0 | 1,571 (87%) | 2.7% | 0.0% | 1,787 | 241 / 295 |
| ONLYOFFICE 10.0.0 | 1,060 (59%) | 12.9% | 0.7% | 1,748 | 179 / 295 |
| LibreOffice 26.8.3.1 | 699 (39%) | 15.5% | 7.4% | 1,730 | 114 / 295 |

LibreOffice couldn't open 5 of them; its averages leave those out. All three used this machine's fonts.
Quire was tuned on the visible part of this collection, so the hidden files are the fairer comparison, and
even those come from the same source.

These files come from LibreOffice's own tests, but passing there means little here: each test checks one
property (`cjklist44` checks a paragraph's numbering type), not where things land on the page. Its source is
still worth reading for file-format questions, above all `.doc` records and the files it gets right and we don't.

`tools/compare-lo.py OUT.json` repeats the LibreOffice run (`--limit 100` for a fixed sample). The ONLYOFFICE
script (its `x2t` converter, offline) is in the corpus state folder under `onlyoffice/`.

Five `cjklist*` references were printed when Word stood in Microsoft JhengHei for a missing font. The same Word
now picks PMingLiU, and Quire matches that within 0.2%: don't spend time on those files.

24 December 2026, on 499 `web/` documents (334 `.docx`, 165 `.doc`, one per site, from Common Crawl), each
against a Word PDF printed in a fresh Word. The first three Quire rows had never seen these documents:

| | OK | .docx | .doc | pages right |
|---|---|---|---|---|
| Quire v0.6.0 | 233 (47%) | 178 | 55 | 424 |
| Quire v0.7.0 | 293 (59%) | 212 | 81 | 451 |
| Quire 0069a66a3 | 367 (74%) | 271 | 96 | 462 |
| Quire a1471d778, after half a day of fixes from them | 417 (84%) | 292 | 125 | 486 |
| ONLYOFFICE 10.0.0 | 221 (44%) | 153 | 68 | 427 |
| LibreOffice | 122 (24%) | 80 | 42 | 393 |

Of the 98 hidden ones Quire went from 72 to 76. Print references one document per Word process: Word keeps the
stand-in it chose for a missing font for the rest of its session, which spoiled about 30 `lo/` references.

25 December 2026, a second batch of 405 `web/` documents, scored before any fixer had seen them:

| | OK |
|---|---|
| Quire v0.7.0 | 275 (68%) |
| Quire 0069a66a3 | 317 (78%) |
| Quire b5b88f1c7 | 346 (85%) |

Both batches then went to the fixers. At 258b486a6, 875 of all 904 are OK: 729 of the 733 visible ones, but 146 of
the 171 hidden ones (85%). Expect about the hidden figure for a new document. Late fixes mostly solve one document;
the visible score no longer says much, only fresh documents do.

## How it works

**Corpus.** About 2,400 `.docx`/`.doc`/`.odt` files, each with a PDF that real Word printed (`NAME.word.pdf`).
The corpus is private and kept outside the repo (`~/dev/projects/quire-corpus`; its state lives in `swarm/` there).
A fixed fifth of it is **hidden** from agents (chosen by a hash of the file name) to catch overfitting.

**Score.** For each document, the share of ink that is missing, extra or misplaced against Word's PDF
(60 dpi raster; words both PDFs place within 2 pt count as matching whatever font draws them).
OK means at most 3% error. Scores are cached by content hash, so rescoring only renders what changed.

**Word on demand.** `swarm.py word` / `probe` send small test documents to a Windows VM with Word and
get its PDF back (batched; about 10–30 s). Probe documents come from `mkdocx.py` in the corpus folder.

**The unit of work is one Word rule, not one document.** A replay of 105 earlier fixes showed fixes that
helped several documents rarely overlapped, and the top 20 fixes gave 65% of all improvement. So:

1. **Diagnosis** (cheap models, read-only): `swarm.py next` hands out one failing document at a time with
   a side-by-side image and its XML; the agent reports an existing rule, a new rule, or "unknown".
2. **Consolidation** (the coordinator): merge duplicate rules, drop ones that are too large or self-contradictory,
   add notes where reports disagree.
3. **Fixing** (strong models, one git worktree each): `swarm.py task` hands out the most valuable open rule
   (at most 4 per agent), preferring rules in source files nobody else is editing.
4. **The gate** (`swarm.py submit`), one submission at a time, first come first served, onto `swarm/main`:
   - rejects changes to tools, fixtures or manifests, and fixes without a new regression-test file
   - rejects merge conflicts as soon as they appear, without waiting for its turn
   - re-renders the whole corpus and runs `cargo test --workspace` in parallel with scoring
   - requires a measurable gain, and that losses stay under a quarter of the gain
   - rejects a fix whose hidden documents get worse overall when any of them breaks
   - requires an explanation (`--worse`) for any visible document that breaks or loses over 5 points
   - checks that open → save → reopen still renders the same
   - then moves `swarm/main` with `git update-ref` and stores the new baseline
5. A fix that covers only part of a rule puts the remainder back on the list (`submit --left`).
6. The user's `main` is only fast-forwarded to `swarm/main` after independent checks: the full test suite,
   a release build of the app, `quire-cli compat tests/compat` and `quire-cli bench`.

## What worked

- **One rule per fixer, checked against real Word.** Duplicate work almost disappeared.
- **The gate.** It rejected 26 submissions: about half were merge conflicts, the rest real
  save-and-reopen bugs, broken tests, regressions and fixes that were too broad. Its rejection messages told agents exactly what to do next.
- **Hidden documents.** They improved alongside the visible ones (15–20% of their error removed per round),
  so fixes were general, not tuned to the visible files.
- **Fixers probing Word before coding.** The best agents built 5–15 tiny probe documents varying one property,
  read Word's exact positions, and only then wrote code.
- **Comparing against the version an agent started from**, not the moving `swarm/main`: before this, every
  agent mistook others' merges for its own regressions.
- **Batch rendering** (`quire-cli pdfs` reads many documents in one process): scoring the whole corpus
  dropped from about 80 s to about 20 s, and the gate from 1–6 minutes to 20–40 s.
- **Fast build profile** (`--profile fast`): about 1 s incremental rebuilds instead of about 9 s.
- **Asking agents what slowed them down** in their final message. Most tool improvements came from that.

## What didn't work, or needs changing

### Diagnosis by cheap models: good at grouping, unreliable at causes

A rule does two jobs. **Grouping** (which documents share a problem, which area it's in) worked: it
routed work and prevented duplicates. **The explained cause** was wrong or too narrow about half the time
by the fixers' account; a fixer re-probes Word anyway, and a wrong theory cost it time. "22 of 24 Luna
rules merged" means the fixer found something worth merging in that area, not that the theory was right.

Next time:
- Ask the cheap model only for grouping: which XML feature, where the first difference is,
  which other documents share it. No theory of the cause.
- Skip diagnosis for documents that match no other document (most rules covered one document):
  hand them straight to a fixer.
- Cheap models leave many documents "unknown" (Luna medium: about half on the harder second batch).
  A second pass with a stronger model on those is worthwhile.

### The score rewards breadth over thoroughness

The corpus rewards fixing whatever is common in these 2,400 files. A thorough fix of a whole area
(every pie-chart label position, every equation structure) earns little here but is what makes the next
unseen document right. The hidden fifth doesn't measure that: it comes from the same collection.

Next time:
- **Keep every Word probe as a permanent test.** Probe documents are small, synthetic and not private;
  with Word's PDF next to them they are exactly Word's behaviour, written down. Today they are thrown away
  in `/tmp`. Kept (e.g. under `tests/word-probes/`), they reward thoroughness directly, catch regressions
  in areas the corpus barely covers, and give a second score: behaviour verified against Word.
- **Give strong models an area, not a rule** (charts, math, VML shapes, floating tables...), with all of
  its documents and the job of probing it systematically. Areas map to source files, which also cuts merge
  conflicts, the most common rejection.
- **Measure on fresh documents.** The real test of generalisation is a new batch from the web. Track
  "fixes needed per new document"; if the work generalises, it should fall steeply with each batch.

Why thorough probing isn't automatically right: Word is the truth for each probe, but the *rule* an agent
infers from a handful of probes can still be wrong. It may vary one property while something it didn't
vary (compatibility mode, font, style inheritance, table vs body) is what really decides, or it may fit a
constant that happens to match four font sizes. Two first-round rules about document-grid line positions
were exactly this, and in round 2 one agent's style-numbering fix had to be undone by another agent's
probes. Kept probes catch this: a later agent's probe that contradicts the rule fails a test.

### No one reviews the code

The gate checks behaviour only. About 14,000 lines went in over two days with almost no human or model
review. Special cases, duplicated logic and unexplained constants are the long-term risk.
Next time: a review pass by a strong model before each release, looking for exactly those.

### Smaller problems we hit

- **The gate was too lenient at first:** 41 documents got worse in round 1 (6 by over 5 points) because it
  only compared total gain and loss. The per-document checks above came from that.
- **Merge conflicts** were the most common rejection (about half). A faster gate and early conflict checks
  helped; area ownership would help more.
- **Partial fixes closed the whole rule** until `--left` existed.
- **PDF-only drawing changes:** the gate scores PDFs, but the app draws with `crates/quire-rune`. A drawing
  change must be made in both; the brief says so now.
- **Scoring artifacts:** the same word repeated on a page could match the wrong copy (fixed: words are
  matched in reading order); unlabelled side-by-side panels misled one diagnosis (labelled now); thin borders
  can vanish at 60 dpi and may score a correct page as wrong (not fixed).
- **Running many agents at once:**
  - Starting dozens of subagents together occasionally fails one with "unknown model".
  - Usage limits stop agents mid-task without warning, sometimes reported as success. Agents' uncommitted
    work survives in their worktrees; resume the same session afterwards.
  - Hand a stopped diagnosis agent's document back to the list (`release.py` in the corpus state folder)
    only after it has really stopped.
- **Disk:** the test builds of eight worktrees took over 500 GB. Debug info is off for them now, and
  `swarm.py` clears a worktree's test builds past 25 GB when it takes a task (the gate: at each submission).
  Delete `target/` in worktrees that are finished.
- **Tooling traps:**
  - `git branch -f` fails silently on a branch another worktree has checked out: use `git update-ref`.
  - `swarm.py` once left a `__pycache__` that an agent committed: it is ignored now.
  - Python 3.14 starts process pools with forkserver, which re-runs a script without a `__main__` guard.
  - If `swarm/main` is changed by hand, the stored baseline's commit must match or the gate rejects everything.
  - The gate runs tests with this machine's fonts (real Times New Roman, Noto CJK, Libertinus Math), and
    GitHub's runner has different ones. The v0.6.0 release build failed on five new tests that measure
    with those fonts. CI now installs Noto CJK and Libertinus Math, and tests that need a font CI can't
    have skip when it's missing. The gate now runs the tests a second time with only CI's fonts
    (`FONTCONFIG_FILE=$PWD/tools/ci-fonts.conf cargo test ...`).

## Models

Not a controlled comparison: models got different rules, Opus ran first and got the most valuable ones,
and the gate was much slower in round 1. Numbers are over both rounds.

| | Opus 5.5 | GPT-6.3 Astra (medium) | Gemini Neon (default) |
|---|---|---|---|
| Fixes merged | 24 | 54 | 24 |
| Rules skipped | 0 of 24 | 8 of 65 | 1 of 34 |
| Gain per fix, median (error points) | **162** | 84 | 69 |
| Error added elsewhere per point gained | 1.4% | 2.4% | **0.7%** |
| Merged at first submission | 67% | 84% | **86%** |
| Lines changed per fix, median (incl. tests) | 128 | **56** | 225 |
| Time per fix per agent (approx.) | ~15 min | ~12 min | **~9 min** |

- **Opus:** the largest fixes; fixed every rule it got, often after discarding a wrong diagnosis.
  Slowest and most expensive per fix. Best for hard, valuable rules.
- **Astra:** cheapest per fix (about a fifth of Opus's output tokens), most merges, smallest diffs.
  Gave up more readily and did the most collateral damage (still low). Whether its small diffs are precise
  or narrow is unknown without a code review. Good for the long tail of small, independent rules.
- **Neon:** least collateral damage, fastest per fix, most thorough (systematic Word probes, whole areas
  such as charts and math), most useful reports about tool gaps. Smallest gain per fix, because thorough
  work earns little on this corpus.
- **Diagnosis:** Gemini Hydrogen found a cause for 98% of its documents, GPT Luna medium for 52–70%.
  Rules from both held up when fixed (8 of 8, 22 of 24), but see above on what that means.
  Luna low explained about as much as medium on easy documents.

25 December, one fresh agent per document: 29 Opus 5.6 sessions took a median of 44 minutes (much of it waiting for
the old gate), 28 Astra sessions 11 minutes and well under half the tokens. Astra got the smaller problems, but also
solved an 11% document Opus had left. Send documents to Astra first, and to Opus what it gives up on.

To actually settle which model fixes best, give the same few rules to each model separately and compare
the code and the results.

**Usage:** in round 2, 12 Astra agents used up the ChatGPT allowance in about 20–30 minutes, and 4 Neon
agents a five-hour Antigravity window in about 20 minutes (check `agy usage` before starting).
Run fewer agents for longer rather than many at once.

## What made the last round efficient

- **The gate takes waiting fixes together:** each is scored on top of the ones before (about 25 s), then all are tested
  once. A crate's tests are linked into one program there. Before, fixes waited up to 43 minutes; now about one.
- **Tests run on another machine** when `STATE/test-host` names one, with the same fonts (setup in `STATE/srv2/`).
- **One fresh agent per document**, with a short brief (`STATE/ONE.md`): re-reading long conversations was most of the cost.
- **Agents claim a cause** (`STATE/claim.py`) before fixing it: three had fixed the same missing-font signs.
- **About 4 agents at a time.** Fourteen overloaded this machine and slowed everyone.
- **No interim reports:** each one wakes the coordinator, which re-reads its whole conversation.
- **Look at page counts too:** a document can score OK with a page missing.

## Recipe for the next round

1. `swarm.py baseline`; check `swarm.py summary`.
2. Grouping pass with a cheap model on failing documents not yet covered by a rule; single-document
   problems go straight to fixers.
3. Consolidate (`consolidate.py` in the corpus state folder is the round-1/2 example).
4. Strong models on areas, a cheap fixer on the long tail; keep every Word probe as a test.
5. Afterwards: full tests, release build, `compat`, `bench`, a code review, then fast-forward `main`.
6. Every few rounds, add a fresh batch of documents and track fixes needed per new document.
