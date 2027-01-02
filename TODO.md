# Current work

**Step 1: Define.** [The list](plans/step-1.md) is complete and waits for Dominic's approval. Nothing is measured or built before that.

**Step 2, first three areas** (Dominic, 1 January 2027). Muse is paused. Three models measure one area each, to see how they compare:

| Area | Issue | Model (all on high) |
| --- | --- | --- |
| [20 Line spacing](plans/areas/20-line-spacing.md) | 99 | GPT-6.2 Sol |
| [18 Indents](plans/areas/18-indents.md) | 100 | DeepSeek V4.1 Flash |
| [39 Paper and margins](plans/areas/39-paper-margins.md) | 101 | Gemini Neon |

- They commit the rules and a script that applies them to a branch (`exams/AUTHOR.md`). Then run `exam.py a20 SCRIPT exams/secret/a20` in `../quire-corpus/sweep/`, check by hand what the issue leaves to writing, and record the result in [plans/results.md](plans/results.md) **before** anything else.
- State: all three failed their first try ([results](plans/results.md)). Paper and margins (Neon) failed its second try too, in 4 of 111 documents. The second try for line spacing (Sol) is paused at the usage limit; its new secret documents are ready. Indents (DeepSeek) waits.
- After a failure the author gets the failed documents, and a tester makes new secret ones (`exams/TESTER.md`).
- `exams/areas.py` makes the issues. Each test compares only what its own area decides.

The trial with 20 single questions ended the same evening. One was tested and failed; the other 19 were closed before a rule came in. Muse's documents for them are in `../quire-corpus/sweep/muse-q*`, the tests in `exams/used/`.

## Areas in progress

18, 20, 39.

## Waiting

- Branch `rtl-letters` (`../quire-swarm/build-rtl`): letters and lines in Hebrew, Arabic, Chinese and Japanese. A head start for areas 63 and 64, not tested on fresh documents.
- Pull request 74: joins of table lines, a head start for area 32. Muse sent fixes on 1 January 2027 that nobody has checked. Don't merge before area 32's turn.

## Known bugs outside the layout

Layout errors aren't listed: each area is measured from scratch. The old list is in Git at `f4391a02`.

**Saving**

- A `.doc` saved as `.docx` loses what doesn't show, such as the text's language. 21 documents then print slightly differently.
- After editing: moved text becomes deleted and inserted, `thaiDistribute` becomes left, and the paper code of `w:pgSz` is lost.
- Once a header or footer is edited: `w:displacedByCustomXml`, bookmarks ending between a table and a paragraph, and some row and cell properties are lost. `w:cr` becomes `w:br`.
- Links and references that go on past a paragraph are taken apart.
- Text one person inserted and another deleted keeps only one of the two changes. A tracked change on a tracked paragraph mark changes on every save.
- A bookmark over table columns loses its first and last column.

**Editing**

- Nothing can be typed inside fields Quire works out itself, and formatting applies to all of it.
- There are no theme colours to pick from.
- Pasting into another document leaves section breaks out, and built-in styles the document doesn't list look like the source.
- A date control in another language shows its stored date.

**App**

- Menu shortcuts almost touch the menu's right edge (Rune's menu).
- Report to Rune, put off by Dominic: a see-through shape has darker pixels along nearly straight edges. Notes in `../quire-corpus/rune-bug/`.

## Waiting for Dominic

- An app icon.
- Release v0.9.1?
- PDF export that keeps JPEGs at full quality?
- Nobody has used the macOS build on a Mac.
