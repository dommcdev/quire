# Proposal: what a layout change must pass

Status: approved by Dominic on 29 December 2026, with one change: a rule may leave small errors on its own cases if each cause is identified and written down (point 1). Built as `tools/gate.py`; [gate.md](gate.md) describes what it does, including the limits on such errors.

The old gate adds up a text position score over real documents and rejects a change when losses pass a quarter of the gains. That rewards errors that cancel out. The new gate asks one question: **is the rule right wherever Word was measured?** Real documents show what else is wrong, but don't vote.

## What blocks a merge

1. **The rule isn't exact on its own cases.** Each change brings a generator of small Word documents and names the causes it fixes, such as `size`. Those causes must be gone in every case, by `tools/exact.py`.
2. **It fails on fresh cases.** The gate runs the generator with a new seed, exports from Word and checks again. The author sees only pass or fail and the number of failures.
3. **Something exact stops being exact.** This covers every case and document, in layout and in pixels. The set only grows.
4. **An unexplained loss.** A real document needs an explanation if its page count was right and becomes wrong, if a named cause appears more often in it, or if its total distance from Word grows by more than 5% and 5 pt.
5. The tests fail, saving and reopening changes a document, or the environment differs from the recorded one.

A better score on real documents isn't required. Small losses are listed in the report and block nothing.

## When a right rule exposes another error

An explanation is a small Word document that shows the new behaviour is right and that names the error left over. Someone other than the author confirms it. The change then merges, the leftover error goes into TODO.md with that document as its test, and it's next in line. If nobody can produce that document, the rule is probably too broad: narrow it, or measure more.

## Keeping the unseen set honest

- The gate never opens or scores the unseen set. The coordinator scores it once per milestone and records totals only. Opening a single case retires the set.
- The old gate told authors how the hidden fifth of its corpus moved and why, and 685 submissions were judged against it. Treat that fifth as seen. From now on fresh generated cases (point 2) are the test against overfitting.
- Reports to authors contain nothing about held-back documents.

## Tried on past changes

Old and new builds over the 2,236 visible documents, with Word's real fonts, at 150 dpi:

| Change | Old gate | Changed | Better / worse | Point 4 | New result |
| --- | --- | ---: | ---: | ---: | --- |
| 600 dpi font sizes (`QV26`, general rule) | held back | 1,638 | 1,344 / 251 | 0 | passes: wrong sizes 5,053,153 → 42,724, more in no document |
| Merged cells (`QAC26`, full rule) | held back | 5 | 5 / 0 | 0 | passes |
| Superscript line height (`N01`) | rejected, 18 worse | 33 | 29 / 3 | 1 | one document to explain |
| Tabs before a list indent (`O56f`) | rejected, 1 worse | 39 | 29 / 9 | 2 | two documents to explain |
| Footnotes (`O56a`) | merged | 71 | 46 / 20 | at least 1 | stopped: a right page count became wrong |

Font sizes show why real documents shouldn't vote. Fixing them left the total distance from Word unchanged (3,975,019 → 3,975,096 pt) and brought 4 million wrong advances into view that the wrong sizes had covered.

**Not tested:** points 1 and 2, because these changes have no generators in the needed form, and the named-cause part of point 4 except for font sizes. The 5% and 5 pt limit was chosen by looking at these five changes, so review it after the first ten merges.

**Cost:** comparing 2,236 documents (6,651 pages) takes about 3.5 minutes on 5 cores, including Quire's export. Fresh Word cases add a few minutes.

**Until plain text is exact** almost no document is, so point 3 protects little. Points 1, 2 and 4 carry the weight. Start with the plain-text cases as the first exact set.
