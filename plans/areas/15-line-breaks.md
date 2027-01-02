# 15. Line breaks
Where a line of Latin, Greek, Cyrillic and mixed text ends. Breaks inside words with an added hyphen: [16](16-hyphenation.md). Asian rules: [63](63-cjk.md). Thai and others: [65](65-thai-indic-others.md). Text beside objects: 50.

## Settings
- **Line break** `w:br` without `w:type` or with `textWrapping` (28% of documents), `w:clear`: `none`, `left`, `right`, `all` (0.3%); Microsoft: unpredictable in print layout. `w:cr`, `w:noBreakHyphen`. Page and column breaks: 23, 42.
- **Latin words may break anywhere** `w:wordWrap` `w:val` off (11 of 613 files).
- **Spaces at the end wrap** `w:wrapTrailSpaces`. **Old Ethiopic rules** `w:applyBreakingRules` (7 files).
- Characters in `w:t`, with `xml:space` `preserve` or `default`; the empty paragraph `w:p` has one line.

## Not in the file
- **The fit:** exact widths, tolerance, spaces at the end that don't count, and what else may hang. In mode 15 justified text takes one more word if its spaces shrink a little (17).
- **Where a break may be:** after spaces; after which hyphens and dashes; at `/`, `\`, `.`, `,`, `@`, `?`, `&`, `%`, `=`, `_` in web and mail addresses; before or after brackets and quotes; around U+00A0, U+202F, U+2060, U+FEFF, U+200B, U+200D, U+00AD, U+2011; between digits, signs and units; at emoji. How far this follows UAX #14's classes is unknown.
- At edges of runs, fields, links, fonts, languages; around pictures in line, equations, content controls, note numbers, symbols, tabs.
- **A word wider than the line:** broken at the last letter that fits, and where that differs beside objects and in cells.
- Lines with a tab at the edge (19), with numbers and hanging indents (18, 27).

## Where it can be set
`w:wordWrap` on paragraph, paragraph style, defaults, table style. The rest is text or document-wide.

## Works together with
Widths (4, 6, 10), capitals, hidden text (14), language (62: French spaces before `;:!?`), alignment, mode, indents, character grid (45), borders on text (12), autofit tables, which ask for the widest word (28), columns and text boxes.

21 a break at a paragraph's end and its space. 27 the first line starts after its number. 65 where Thai, Khmer, Tibetan, Ethiopic and others break. 16 no division where `w:wordWrap` lets a word break anywhere, or at a typed hyphen. Also 19, 37, 38, 48, 50, 58, 60, 63, 64, 66, 74, as their entries say.

## Extremes
Width of zero, negative, less than a letter; one word of 10,000 letters; only spaces, hyphens or breaks; a line that fits to the last 1/1024 twip and one that doesn't; 100 breaks in a row; a break as last or only character; a line with only a picture too wide for it; text with every pair of signs.

## Questions for step 2
1. Between which pairs of characters may a line end? A full table over classes of characters, by mode and language.
2. Is it the same when a run, font, field, link or language changes there?
3. What is the exact limit for fitting, in each mode, alignment and place?
4. Which characters hang over the edge: spaces, no-break and wide spaces, tabs, others?
5. How is a too long word cut: by letters, clusters, ligatures, marks, emoji?
6. What does `w:wordWrap` off change for Latin text with and without Asian text?
7. What does `w:clear` do beside floating objects?
8. What does a line break do at a paragraph's end or start, to spacing, alignment and numbering?
9. Do `w:wrapTrailSpaces` and `w:applyBreakingRules` change anything today, and in which mode?
10. Does a picture, equation or note number break from the letter beside it?
