# The mismatch finder

`tools/find.py` writes random documents, compares Word's PDF with Quire's, shrinks each difference to the smallest document that still shows it, and groups the results by likely cause. No AI is involved while it runs. It finds errors; it doesn't explain Word's rule.

## Use

```sh
cargo build --release -p quire-cli
tools/find.py run --cli target/release/quire-cli --seed 7 --docs 300 --shrink 60   # go on by running it again
tools/find.py report            # groups, most common features first, each with its smallest document
tools/find.py score             # the numbers below
tools/find.py recheck --cli OTHER-QUIRE   # which groups are fixed in another build? Needs no Word
```

`--docs` is the number of random documents, `--shrink` the number of differences to follow up. Ctrl+C stops after the batch in Word. Results are in `quire-corpus/finder/runs/SEED-CLI/`. Everything on the way there, Word's PDFs included, is in memory in `/tmp/opencode/finder`: after a restart of the machine, unfinished shrinking starts again.

## How it works

- **Documents** copy the habits of one real document each: its fonts, sizes, spacing, alignment, margins, paper and mode from the counts in `quire-corpus/census`, and only the features it uses. The text is made up.
- **Comparing** uses `tools/exact.py`: layout first, pixels only if the layout is exact. A difference is a kind and a size: *tiny* is under half a printer dot, *small* up to two dots.
- **Shrinking** tries up to 19 smaller documents per difference and round, many differences side by side, 100 documents per turn with Word. At the end Word prints the result once more to see if it repeats.
- **Choosing**: blocks that a cause found before would explain are left out first. If the difference goes away with them, it counts as explained.
- **Groups** share a kind and the features left. `tools/find-known.json` lists what is known already.

## Scorecard

**29 December 2026, 20:45, first run (seed `t`, `main` at `b0e956e`), still going:**

| | |
| --- | --- |
| Random documents | 228; 18 exact (8%), 43% with several pages, none that Word can't open |
| Speed | 3,819 documents an hour printed by Word, 46% of the time waiting for the lock |
| Shrunk differences | 28, none lost; median 50 Word calls, worst 159 |
| Size, median | paragraphs 6 → 1, runs 12 → 1, words 54 → 1, settings 30 → 2 |
| Size, worst | paragraphs 3, runs 3, words 12, settings 11; 27 of 28 clear (≤ 3 paragraphs, ≤ 4 runs, ≤ 8 settings) |
| Groups | 27, of which 5 known |
| Checked by hand | all 28: 28 real, 0 false alarms, 3 slipped to another cause while shrinking (cause since removed) |
| Known errors found again | not run yet |
| Written to disk | about 0.1 MB per 1,000 documents |

## Weaknesses

- Most of the time goes to waiting for Word.
- Shrinking can slip from one cause to another of the same kind and size.
- Groups split too finely: nearly every difference is a group of its own so far.
- It can't find what it doesn't write: floating objects, text boxes, footnotes, equations, scripts other than Latin, right-to-left text, fields other than page numbers, nested tables, binary DOC, cached or missing fonts.

## Known errors it should find again

Chosen on 29 December 2026, **before** running the finder on any old build. Each was fixed by the commit named. An error counts as found if the finder, started on a build without the fix, produces a shrunk document whose difference disappears with exactly that commit.

| # | Error | Fixed by |
| --- | --- | --- |
| E1 | Page ends with keep with next, keep lines and widow control | `cb0f393` |
| E2 | Column edges | `23b8d75` |
| E3 | Place and thickness of underlines | `23b8d75` |
| E4 | Letter spacing in whole dots | `23b8d75` |
| E5 | Font size in whole dots | `23b8d75` |
| E6 | Letter spacing of half a dot, such as 18 twips | `8d7e174` |
| E7 | Text cut at hyphens, accented letters as one glyph | `fb79631` |
| E8 | Space between paragraphs after page breaks | `f9dbf7a` |
| E9 | Baselines, with mixed fonts and otherwise | `ed263e1` |
| E10 | Kerning across runs | `d681310` |
| E11 | Text cut where runs meet | `ccf35ab` |
| E12 | Pages with less than half an inch for text, and the edges of underlines | `0ae7e90` |
| E13 | Segoe UI's italics, wrongly kerned | `9496267` |
| E14 | Line breaks at the limit | `315fa74` |

Two runs cover them: one on the build before all of these (`d681310^`) and one on `23b8d75`, where text is already on Word's dots and doesn't hide the rest. Every shrunk document is then drawn by the builds in between to see which commit removes its difference.
