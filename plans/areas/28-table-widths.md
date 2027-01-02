# 28. Table and column widths, indent, alignment
How wide a table and its columns are and where the table stands between the margins. Floating position is [37](37-floating-tables.md), merged cells [31](31-merged-cells.md), cell margins [30](30-cell-margins.md).

## Settings
Shared types: `w:CT_TblWidth/` (width), `w:CT_OnOffOnly/` (switch).
- **Table**, `w:tbl` with `w:tblPr`, `w:tblGrid`, then rows. 49% of documents. At most 63 cells in a row; more and Word won't open the file.
- **Preferred table width**, `w:tblW`: `w:type` `auto` (28%), `dxa` (twips, 31%), `pct` (fiftieths of a percent, 7%; a number with `%` is whole percent and overrides the type), `nil` (read as auto). `w:w` 0 to 32767, 0 means auto; also with a unit (`mm`, `cm`, `in`, `pt`, `pc`, `pi`). Absent: auto.
- **Column grid**, `w:gridCol` `w:w` in twips, one per column (5 files by PHPWord add `w:type` `dxa`, which no schema knows). Absent, too few, too many, 0, or at odds with the cells: to measure.
- **Preferred cell width**, `w:tcW`: same types and values; `dxa` 47%, `pct` 5%, `auto` 3%. 0 and `nil` mean auto.
- Word's AutoFit commands write these: fit to contents (`auto`), fit to window (`pct` 100%), fixed width.
- **Column sizing**, `w:tblLayout` `w:type`: `autofit` (34%) or `fixed` (26%). Absent: autofit.
- **Alignment**, `w:jc` on the table and on a row: `left`, `center`, `right` (11% not left), and `start`, `end` in newer files. Absent: left, with the indent.
- **Indent from the margin**, `w:tblInd` (22%): `w:w`, may be negative; `dxa`, `nil`, `auto`, `pct`. Microsoft says it also counts for centred and right-aligned tables, our notes say it doesn't.
- **Don't wrap text**, `w:noWrap` (6%): `w:val` `on`/`off` (also 1/0, true/false; absent value = on).
- **Right-to-left table**, `w:bidiVisual` (1%): columns run from the right; left and right swap meaning. Ignored in table styles.
- **Exceptions for a row**, `w:tblPrEx`: its own `w:tblW`, `w:jc`, `w:tblCellSpacing`, `w:tblInd`, `w:tblBorders`, `w:shd`, `w:tblLayout`, `w:tblCellMar`, `w:tblLook`. Width, indent and layout only count on the first row and then for the whole table; layout only when it is `fixed`.
- **Cell**, `w:tc` with `w:tcPr`. Every cell must end with a paragraph.

## Not in the file
- The autofit algorithm: narrowest and widest width of each cell's content, how the free width is shared, what happens when nothing fits, when the saved grid is trusted and when it is worked out again.
- What counts as narrowest: longest word, picture, nested table, number with its hyphens, field, no-break space, forced line break, tab, hanging or negative indent, list label.
- Rounding of column edges to twips and printer dots; which column takes the leftover twips.
- Where the left edge stands: text or border on the margin, by compatibility mode.
- Smallest column width, widest table, tables wider than the page.
- The default table style usually gives every table margins of 108 twips left and right.

## Where it can be set
Direct on table, row exception, cell. Table style: `w:jc`, `w:tblInd`, and `w:noWrap` (in a conditional style it applies to whole rows); `w:tblW`, `w:tblLayout`, `w:bidiVisual` and `w:tcW` are not allowed there.
Dialogs: Table Properties > Table (preferred width in inches or percent, alignment left, center, right, indent from left, wrapping), Column and Cell (preferred width), Options (default cell margins, spacing between cells, "Automatically resize to fit contents"); AutoFit Contents, AutoFit Window, Fixed Column Width.

## Works together with
- [30](30-cell-margins.md) cell margins and spacing are part of the minimum; [32](32-table-borders.md) border thickness moves edges and takes width; [31](31-merged-cells.md) merged cells spread their needs over columns; [36](36-nested-tables.md) the inner table sets the outer's minimum; [38](38-turned-text.md) turned text swaps width and height; [37](37-floating-tables.md).
- 3: `layoutRawTableWidth`, `layoutTableRowsApart`, `doNotAutofitConstrainedTables`, `autofitToFirstFixedWidthCell`, `growAutofit`, `alignTablesRowByRow`, `doNotBreakConstrainedForcedTable`, `useWord2002TableStyleRules`. 2: every mode.
- 48, 49: pictures in cells, and tables beside floating objects. 42: column as the available width. 64: right-to-left. 19: a single decimal tab aligns cell text by itself. 15: break opportunities.
- 4 widths of letters, on paper or exact, in a column's minimum; 27 the label in a column's minimum; 6 kerning in a column's minimum; 26 bullets in a column's minimum. Also 16, 24, 29, 34, 39, 45, 50, 55, 58, 60, 61, 63, 65, 66, 70, 71, as their entries say.

## Extremes
- Column of 0, 1 twip, narrower than its margins, narrower than one letter; table of 1 twip, 22 in, wider than the paper; percent of 0, 1, 100, 600; percent cells that add up to less or more than 100%.
- Cells whose widths disagree between rows, with the grid, with the table width; widths only in some rows.
- Indent beyond the left paper edge, beyond the right margin; indent with centre or right.
- 1 column, 63 columns; empty table; one very long word, a URL, a wide picture; content that changes width between pages (page number).
- Places: body, column, cell, header, footer, footnote, endnote, text box, comment; beside a floating object; in a right-to-left section.
- Modes 15, 14, 12, 11, none; `.doc`.

## Questions for step 2
1. With `autofit` and a saved grid that no longer fits the content, does Word work the widths out again when printing, and in which cases does it keep the grid?
2. What exactly is the narrowest and the widest width of a paragraph with indents, tabs, list label, fields, line breaks, pictures, equations, ruby, hidden text or several scripts?
3. How is free width shared between auto, twip and percent columns, for every mix? How is it taken away when there is too little?
4. Does the indent count with `center` and `right`, in each mode, for left-to-right and right-to-left tables?
5. Which edge meets the margin (text, border, cell) in each mode, with and without borders, spacing and `w:tblInd`?
6. Which row decides when rows have different `w:jc`, exceptions or first-cell margins? What does `alignTablesRowByRow` change?
7. What does each of the other listed layout options do to widths, in fixed, autofit and percent tables, in cells and beside a floating object?
8. What is done with missing, extra, zero or negative grid columns in fixed and autofit tables?
9. What is 100% in a cell, a column, a text box, a header, beside a floating object, in old modes?
10. How are left-over twips given out, and is the rule the same for growing, shrinking, percent and merged columns?
11. A merged cell over auto, twip and percent columns needs more room: how much of it does each column get? (Our notes have fitted weights, not a reason.)
12. What limits do 0 width, 22 in and 32767 run into, and what does Word print for values past them?
13. Does a tracked change of grid or widths ([61](61-tracked-changes-comments.md)) print the old or new widths?
14. Does `w:noWrap` differ between fixed and autofit tables, and with each kind of `w:tcW`?
15. Two tables with nothing between them, or only a hidden paragraph: when does Word join them, and what then of widths, borders, headers, bands and position?
