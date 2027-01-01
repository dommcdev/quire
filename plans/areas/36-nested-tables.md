# 36. Nested tables
A table inside a cell. All settings of 28 to 38 apply again; this area is about what the nesting changes.

## Settings
- **Nesting**: `w:tbl` inside `w:tc` (3% of documents), any depth; Word must find a paragraph after the inner table, at the end of the cell. No setting of its own.
- `w:tblpPr` on the inner table makes it float inside the cell ([37](37-floating-tables.md)).

## Not in the file
- Word treats the empty paragraph after an inner table at the end of a cell specially; its height may not count.
- The inner table's place: its left edge against the cell's text edge, by mode.
- The width 100% stands for; the inner table's share in the outer autofit.
- How an inner table splits with the outer row over pages; whether its header rows repeat and its "can't split" counts.
- In `.doc`, nesting is stored by depth numbers on paragraphs ([70](70-old-doc-files.md)).

## Where it can be set
As for any table. Whether the outer table style's text settings, margins and conditions reach the inner table is a question.

## Works together with
- [28](28-table-widths.md) both widths depend on each other; [29](29-row-heights.md), [30](30-cell-margins.md), [32](32-table-borders.md) inner borders beside outer borders; [33](33-cell-shading.md); [34](34-table-styles.md); [35](35-tables-across-pages.md); [38](38-turned-text.md) table inside a turned cell; [45](45-line-grid.md); 2, 3.
- Also 37, 49, 70, as their entries say.

## Extremes
- Depth 2, 3, 10 and the deepest Word allows; inner table wider than its cell, in a fixed, autofit, exact, merged or turned cell; as the only content, as first, in the middle, twice in a row; after hidden paragraphs; with the closing paragraph at 1 pt, 72 pt, with spacing, hidden, or not empty.
- Inner table taller than a page; outer header row with an inner table; negative indent of the inner table.
- Places: in a header, text box, note, floating table.

## Questions for step 2
1. When does the paragraph after an inner table take height, and how much, in each mode?
2. Where is the inner left edge for each alignment, indent, margin and border, in each mode?
3. What is the inner table's full width for percent, fixed and autofit, when the outer column is fixed, auto or percent?
4. What minimum and preferred width does an inner table give its outer column?
5. Do inner rows split over pages as outer rows do? Do headers repeat?
6. What reaches the inner table from the outer style, conditions, defaults and row exceptions?
7. How do inner and outer borders and shading overlap when margins are 0?
8. Does vertical alignment treat the inner table as one block?
9. At which depth does Word refuse the file, leave tables out or lay them out another way?
