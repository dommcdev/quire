# 10. Letter spacing and scaled width
Wider, narrower and fitted text. Kerning is [06](06-letter-positions.md); spacing that the page's character grid adds is 45; Asian squeezing is 63.

## Settings
- **Spacing** `w:spacing` `w:val` in a run: twips, −31680 to 31680 (condensed 11%, expanded 8% of documents). In documents mostly −0.05 to −0.5 and 0.05 to 0.75 pt, up to 5 pt.
- **Width** `w:w` `w:val`: 1 to 600 percent (3%); Microsoft: 0 isn't allowed. 100 or absent: normal.
- **Fit into a width** `w:fitText`: `w:val` twips, 0 to 31680, and `w:id`. Neighbours with the same `w:id` are fitted together; no `w:id` counts as 0. Microsoft: wins over `w:spacing` and `w:eastAsianLayout`; ignored in equations, content controls and text against the paragraph's direction.
- **Whole points only** `w:spacingInWholePoints`: cut down to points.

## Not in the file
- Rounding: once for line breaks, once in printer dots. Ligatures go when spacing is on. Whether the last letter of a word, line, field or run gets the spacing.
- Scaled width: letters' outlines are stretched, hinted widths aren't simply multiplied; notes name `xAvgCharWidth` as its base.
- Fitting: whether spacing or scaling is used, and between what.

## Where it can be set
Direct, character and paragraph style, defaults, table style, numbering level, paragraph mark. `w:fitText` directly only.

## Works together with
Line breaks (15), justified and distributed lines (17), tabs and leaders (19), underline (11), Arabic, where letters are joined (64), Asian grid and punctuation (45, 63), kerning limit, superscript, small capitals, hyphens added by Word (16), symbols.

20 letters stretched in width only?. Also 04, 12, 13, 30, 48, 65, 74, as their entries say.

## Extremes
−31680, −100, −1, 1, 31680 and beyond; condensed so far that letters run backwards; spaces, tabs or marks only; 0, 1, 33, 99, 101, 600, 601 percent; fit widths of 0, 1, smaller than a letter and wider than the line; one letter; fitted text that would wrap; spacing plus width plus kerning.

## Questions for step 2
1. Does each letter, space, tab, mark, hyphen and last letter of a line get the spacing? In centred and right-aligned lines?
2. Which ligatures, joined Arabic letters and marks survive it?
3. Exact line-break and printed widths for `w:w`, by font and size; is the rounding the same for kerned text?
4. Does `w:w` change spaces, leaders, underline, borders, symbols and simulated bold?
5. How does `w:fitText` share the difference, and what does it do at a line's end, across fields and across formats?
6. Condensed by more than a letter's width: do letters stop at zero, overlap, run backwards, or is the value cut?
7. What do values outside the range do?
8. Does `w:spacingInWholePoints` still count, and how does it cut negative values?
