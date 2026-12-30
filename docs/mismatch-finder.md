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

## Try it on a Quire with planted errors

```sh
tools/find.py run --cli PLANTED --name planted --seed 99 --docs 800 --shrink 100   # about two hours
tools/find.py report planted
tools/find.py recheck planted --cli GOOD   # FIXED: what the good build doesn't have, so the planted errors
```

## Scorecard

**29 December 2026, seed `t`, Quire built from `main` at `b0e956e`** (run `t-3fd24c5e`). Settings of the tool, its groups and the list of known causes were still changed during this run.

| | |
| --- | --- |
| Random documents | 800; 45 exact (6%), 46% with several pages, none that Word can't open |
| Most common kinds | tiny and small advances (83% and 77% of documents), large advances (46%), small line starts (41%) |
| Speed | 10,432 documents printed in 1.7 hours: 6,065 an hour, 8,218 without waiting; 26% of the time waiting for the lock |
| Shrunk differences | 104 of 110. Five gave up after 500 Word calls, one didn't happen again. 27 more were explained by a cause already found |
| Word calls per shrunk difference | median 54, worst 477 |
| Size, median | paragraphs 8 → 1, runs 14 → 1, words 70 → 1, settings 43 → 3 |
| Size, worst after shrinking | 16 paragraphs, 10 runs, 95 words, 22 settings |
| Clear cases (≤ 3 paragraphs, ≤ 4 runs, ≤ 8 settings) | 97 of 104 |
| Groups | 49: 20 known, 29 new. 63 of 104 differences are in known groups |
| Checked by hand, all 104 | 101 real, 3 false alarms (two pictures Word's PDF export scales down, one rounding of written numbers), 10 in the wrong group |
| Written to disk | 0.4 MB per 1,000 documents printed |

**Known errors found again: 5 of 14**, with two old builds and the same 800 documents: `c193565`, before all fixes (55 differences shrunk), and `23b8d75`, before the later ones (62 shrunk).

| Error | Found | First after | Smallest example |
| --- | --- | --- | --- |
| E3 underlines | 4x | 0.2 h, 1,403 documents printed | 1 word, 1 setting |
| E5 font size | 2x | 0.1 h, 626 | 1 word, no settings |
| E7 hyphens, accents | 2x and 9x | 0.3 h, 1,026 | 1 word, 1 setting |
| E9 baselines | 6x | 0.1 h, 1,115 | 1 word, 1 setting |
| E12 little room, underline edges | 4x | 0.5 h, 1,677 | 1 word, 2 settings |
| E1, E2, E4, E6, E8, E10, E11, E13, E14 | **missed** | | |

E2 to E5 were fixed in one commit, so there the kind and the features left decide which error it was. Otherwise the commit that removes the difference decides. Of the missed ones, the fix for E8 changes none of the 800 documents, and those for E13, E1, E10, E6 and E14 change 1, 4, 9, 15 and 19. The fix for E11 changes 216, but none of them was shrunk for it.

## New findings

In `quire-corpus/finder/runs/t-3fd24c5e/differences/`, with both PDFs. Not in the notes searched for known causes; nobody has worked out Word's rules yet.

- `00443-page-break`: an empty paragraph kept with the next, in two columns before a continuous section, gives Quire a second page.
- `00334-missing-image`: a tall table in a footer starts 341 pt higher in Quire.
- `00220-colour`: tab stops beyond the edge of a table cell; the text wraps to other lines, so rows get other heights.
- `00137-missing-fill`: Word stretches the last line of a justified paragraph before a section break in Word 2007 mode.
- `00199-advance-tiny`, `00704-advance-tiny`, `00089-advance-tiny`: Word also cuts text at dashes and no-break spaces, which moves letters. Dashes come up in four groups.
- `00031-advance-small`, `00037-line-start-small`: text next to a page number is a dot off.
- `00152-missing-line`, `00094-fill-position-across-large`: Quire doesn't strike through or highlight a tab.
- `00227-glyph`, `00766-missing-glyph`: accented letters in Cambria with kerning.
- `00041-pixels-colour-rounding`: Word writes colours with three decimals. One step of 255, but text colour is in 54% of real documents.

## Weaknesses

- **It finds common causes, not rare ones.** An error in one document of a hundred is mostly missed. Those hidden behind a common difference of the same kind are, too.
- **Much of what it finds is known**, 61% here. Most smallest documents have one to three features, so a hand-made list of documents with one or two features each would find many of them for less. What that wouldn't give are the combinations, such as `00443` and `00334`. This wasn't measured.
- **Page breaks shrink badly**: they depend on everything before them. All five that gave up are kinds that depend on the place in the document, such as pictures or text missing from a page.
- **Groups are rough.** One cause can be in several groups, and a common feature can pull in a different cause. "New" only means that `tools/find-known.json` has no rule for it.
- Shrinking can slip from one cause to another of the same kind and size.
- It can't find what it doesn't write: floating objects, text boxes, footnotes, equations, scripts other than Latin, right-to-left text, fields other than page numbers, nested tables, binary DOC, cached or missing fonts. Nor does it look at the screen, editing or saving.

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
