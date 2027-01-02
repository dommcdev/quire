# Current work

**Step 1: Define.** [The list](plans/step-1.md) is complete and waits for Dominic's approval. Nothing is measured or built before that.

**Trial of step 2** (Dominic, 1 January 2027): 20 questions from eight areas are open as issues 78 to 97 for Muse. Results go into [plans/results.md](plans/results.md).

- For each question Muse opens a pull request with a rule and a script that applies it. Then run `exam.py TOPIC SCRIPT exams/secret/TOPIC` in `../quire-corpus/sweep/` and record the result **before** anything else.
- After a failure Muse gets the failed documents, and a tester makes new secret ones (`exams/TESTER.md`).
- `exams/questions.py` there makes the issues, `printq.py` prints for everyone waiting at once (240 documents in 67 s).

- **After the trial: whole areas** (Dominic). Change `exams/questions.py`, `exams/TESTER.md`, `exam.py` and `muse.sh` from questions to areas, and use what the trial's failures teach.

## Areas in progress

The eight trial areas: 8, 9, 18, 20, 22, 29, 36, 44.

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
