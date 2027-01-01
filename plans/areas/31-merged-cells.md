# 31. Merged cells and uneven rows
Cells across several columns or rows, and rows that start late or end early. Their borders are in [32](32-table-borders.md).

## Settings
Shared types: `w:CT_DecimalNumber/` (`w:val`), `w:CT_TblWidth/` (`w:w`, `w:type`).
- **Merged across**, `w:gridSpan` (23%): number of grid columns. 0 counts as 1; absent: 1.
- **Merged across, old form**, `w:hMerge`: `restart`, `continue` (also when the value is absent).
- **Merged down**, `w:vMerge` (12%): `restart`, `continue` (also when the value is absent). Word tries to use `continue` even with no `restart` above it.
- **Columns skipped before the first cell**, `w:gridBefore`, and **after the last**, `w:gridAfter` (uneven rows 3%): 0 or more; negative is ignored; more than the grid has is "unpredictable" by Microsoft's own note.
- **Widths of the skipped parts**, `w:wBefore`, `w:wAfter`: types `auto`, `dxa`, `pct`, `nil`.

## Not in the file
- What a merged cell needs beyond its columns or rows is given to some of them; which ones, and how much.
- What becomes of text in the continuation cells of a merge down.
- Cells of one merge that don't line up in columns or have different spans.
- The grid Word builds when rows have different cells: a column edge for every cell edge.

## Where it can be set
Direct only. Table styles allow none of these.

## Works together with
- [28](28-table-widths.md) both column algorithms; [29](29-row-heights.md) which row takes the excess; [30](30-cell-margins.md) vertical alignment over the whole merge; [32](32-table-borders.md) whose borders count at each edge; [33](33-cell-shading.md) shading of continuation cells; [34](34-table-styles.md) which condition (first column, band, corner) a merged cell gets; [35](35-tables-across-pages.md) a merge cut by a page end or by repeated headers; [38](38-turned-text.md); [61](61-tracked-changes-comments.md) `w:cellMerge`; 64 right-to-left.
- Also 27, 49, 60, as their entries say.

## Extremes
- A span over all columns, over more columns than exist, over columns of zero width; every row with different spans; a table where no single cell stands in some column.
- A merge down over the whole table, over a page, starting in a header row, from a row with exact height, ending in a hidden or deleted row; `restart` with no continuation; `continue` in the first row, or under a cell of another width.
- A row with skipped columns only at the left, only at the right, both; first row shorter than the others; skipped columns with borders and shading beside them.
- Merges in both directions at once; nested table in a merged cell; `w:hMerge` and `w:gridSpan` together.
- Modes 15 to 11, `.doc`.

## Questions for step 2
1. How are a merged cell's minimum, preferred and written width shared between its columns, in fixed and autofit tables, when several merges overlap?
2. When a merge down needs more height, which rows grow if the last one is exact, at least, hidden or a header?
3. Which continuation cells are joined when edges, spans or widths don't match?
4. What does `continue` without `restart` print, in each mode?
5. Does `w:hMerge` print exactly as the same `w:gridSpan`?
6. What decides an uneven row's start: grid columns, `w:wBefore`, or both? Which wins if they disagree?
7. Does an autofit table use `w:wBefore` and `w:wAfter` as wishes like cells?
8. Where does a centred or right-aligned uneven row stand?
9. Do properties of a continuation cell (margins, borders, shading, no wrap, turned text) still count, each of them?
10. What does a merge look like after a page cut: text, alignment, borders, shading?
