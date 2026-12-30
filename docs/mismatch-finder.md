# The mismatch finder

`tools/find.py` writes random documents, compares Word's PDF with Quire's, shrinks each difference to the smallest document that still shows it, and groups the results by likely cause. No AI is involved while it runs.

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
