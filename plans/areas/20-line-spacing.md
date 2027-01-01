# 20. Line spacing
Height of a line and where the letters stand in it. Space between paragraphs is [21](21-space-before-after.md), the page's line grid 45, rows 29.

## Settings
- **Line height** `w:spacing` `w:line` with `w:lineRule`:
  - `auto`: 240ths of a line. Single (89% of documents), 1.15 (265 files), 1.08 (179), 1.5 (156), double (31), down to 0.06.
  - `exact`: twips (14%), mostly 12, 10 and 20 pt, also 1 and 5 pt.
  - `atLeast`: twips (9%), also 0.
  - Absent: 240, `auto`. Negative values are in real files.
- **Placing letters of several sizes** `w:textAlignment` `w:val` (2%): `top`, `center`, `baseline`, `bottom`, `auto`.
- **Old options:** `w:noLeading`, `w:noExtraLineSpacing`, `w:spaceForUL`, `w:suppressTopSpacing`, `w:suppressSpacingAtTopOfPage`, `w:suppressBottomSpacing`, `w:suppressTopSpacingWP`, `w:noSpaceRaiseLower`.
- Settings of the paragraph mark `w:rPr`, which alone fills an empty paragraph `w:p` (97% of documents have one).

## Not in the file
- Heights of fonts (4) and how the tallest rise and deepest fall of a line combine; whether spaces, hidden text, marks, tabs and breaks count.
- Where added height goes: below with `auto` above 1, above with `atLeast`, a fifth below with `exact`; factors below 1.
- What `auto` multiplies when the line has a picture, equation, raised text or Asian letters.
- Rounding to 1/4096 pt and dots, and how lines add up down the page.
- Cutting of letters and pictures in `exact` lines, on the page and at its top.

## Where it can be set
Direct, paragraph style, defaults, table style with conditions (34 tells which wins). Not in numbering levels, by Microsoft's notes.

## Works together with
Fonts and sizes, labels of lists (26, 27), raised text (8), ruby and marks for emphasis (63), pictures in line (48), equations (66), grid (45), page ends: what hangs into the margin (23), footnotes, highlight and borders (11, 12, 22), cells' centring (30), columns, frames and drop caps (24), line numbers.

21 space counted in lines, and how both round down the page. 13 effects in exact lines. Also 05, 09, 10, 14, 29, 34, 35, 38, 40, 50, 55, 58, 60, 65, 69, 70, as their entries say.

## Extremes
`auto` of 0, 1, 15, 239, 241, 31680; `exact` of 0, 1 twip, lower than the letters, 1584 pt and more; negative for each rule; `w:line` without `w:lineRule` and the other way round; 1 pt beside 400 pt; a line of spaces, of a tab, a break or a hidden run; a picture in an `exact` line; a line higher than the page.

## Questions for step 2
1. Which characters and objects of a line count towards its rise and fall, in each rule?
2. For `auto`: what exactly is multiplied, above and below 1, with mixed fonts and objects?
3. What do 0, negative and missing values mean, in each rule?
4. Where's the baseline in `exact` and `atLeast` lines, in each mode, with `w:noExtraLineSpacing`?
5. Which font, size and script decides an empty paragraph, an empty cell, a line with only a break?
6. What does each value of `w:textAlignment` do, with pictures, raised text, labels and vertical text?
7. What's cut off in low lines: at which edge, on paper and beside shading?
8. What do the top-of-page and bottom options do in each mode?
9. Is a line with a break, or the last line, different in height?
10. Are lines in cells, boxes, headers and notes measured the same?
