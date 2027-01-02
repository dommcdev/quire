# 30. Cell margins and vertical alignment
Space inside cells, space between cells, fitting text to a cell, and top, centre or bottom alignment. Widths are [28](28-table-widths.md), heights [29](29-row-heights.md).

## Settings
Shared types: `w:CT_TblWidth/`, `w:CT_TblWidthDxaNil/` (width), `w:CT_OnOffOnly/` (switch).
- **Cell margins of the table**, `w:tblCellMar`, and **of one cell**, `w:tcMar` (6%): sides `w:top`, `w:left` or `w:start`, `w:bottom`, `w:right` or `w:end`. `w:w` in twips, 0 or more; `w:type` `dxa`, `nil`, `pct`, `auto`. Left and right are set in 18% of documents, top and bottom in 5%. Absent: 0 top and bottom, 108 left and right from Word's normal table style, 0 without any style. `nil` on a cell: ignored, so the table's margin counts. `pct` and `auto`: 0 in the table's margins.
- **Space between cells**, `w:tblCellSpacing` (0.3%), on the table, a row or a row exception: `w:w`, `dxa`; `pct` and `auto` count as 0. Each cell then has borders of its own.
- **Fit text**, `w:tcFitText` (one document): `w:val` `on`, `off`. Stretches or squeezes the first paragraph's text to the cell width. Not allowed in styles.
- **Vertical alignment**, `w:vAlign` in `w:tcPr` of a `w:tc` (26%): `top`, `center`, `bottom`. `both` is not accepted in a cell. Absent: top.

## Not in the file
- Whether one cell's top margin moves the text of the whole row (our notes say so).
- How spacing adds up between two cells and at the table's edge (our notes say double).
- How text is scaled for fitting: letters, gaps or both; which characters are left alone.
- Rounding of centred positions; what happens when the content is taller than the cell.

## Where it can be set
Direct on cell, row exception (`w:tblPrEx`), table, table style, conditional style (where `w:tcMar`, `w:vAlign` and `w:noWrap` then apply to whole rows even if the condition is a column or corner), base style, document default table style.
Dialogs: Cell Options ("Same as the whole table", four margins, "Wrap text", "Fit text"), Table Options (default cell margins, "Allow spacing between cells"), Cell vertical alignment (Top, Center, Bottom).

## Works together with
- [32](32-table-borders.md): half the border stands inside the margin; spacing separates borders and changes conflicts. [33](33-cell-shading.md): table shading shows only in the spacing. [28](28-table-widths.md): margins and spacing in the minimum width and the table's left edge. [35](35-tables-across-pages.md): margins repeated at a page cut. [31](31-merged-cells.md): alignment over merged rows. [38](38-turned-text.md): which side is "top" when text is turned. 64: left and right swap in right-to-left tables.
- 18: negative paragraph indents reach into the margin. 10: letter scaling and `w:fitText` on runs. 49: floating object in a cell.
- 3: `doNotVertAlignCellWithSp` (cells with a floating shape stay at the top).
- Also 19, 20, 21, 22, 29, 34, 36, 66, 70, as their entries say.

## Extremes
- Margins of 0, 1, 1440, more than half the cell, more than the whole cell, above 31680, negative, 65280; different in every cell of a row; only one side written; `w:start` and `w:left` both written.
- Spacing of 0 written out, 1, 720; spacing with no borders, with merged cells, with percent widths.
- Fitting an empty cell, one letter, a tab, a line break, two paragraphs, a field, Arabic, Chinese, a picture.
- Bottom alignment with a row split over pages, an exact row, an empty last paragraph, a nested table, a note reference.
- Places: body, header, text box, nested and floating tables. Modes 15 to 11.

## Questions for step 2
1. In which order do cell, conditional style, style, exception and table margins override each other, side by side, and what if `w:left` and `w:start` are both there?
2. Which margin does a merged cell use from its continuation cells?
3. What is a cell's text width when the border is wider than its margin?
4. What differs between `w:tblCellSpacing` 0 and none at all?
5. How does spacing combine with fixed, percent and autofit widths, with alignment, indent and each mode?
6. Which spacing wins when table, exception and row disagree?
7. By what rule does `w:tcFitText` scale: which share is gaps, which is letters, and is there a limit?
8. How does vertical alignment place content taller than its row, or split over pages?
9. Is empty space after the last paragraph part of the content for centre and bottom?
10. What does `doNotVertAlignCellWithSp` change, for which objects?
11. What happens with vertical alignment in turned cells, and with cells holding only hidden text?
