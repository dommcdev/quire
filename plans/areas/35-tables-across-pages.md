# 35. Tables across pages: split rows, repeated headers
Where a table breaks between pages or columns and what is drawn at the cut. Floating tables are [37](37-floating-tables.md), row heights [29](29-row-heights.md).

## Settings
Shared type: `w:CT_OnOffOnly/` with `w:val` `on`, `off`; no value = on.
- **Don't split the row**, `w:cantSplit` (7%). Dialog: "Allow row to break across pages".
- **Repeat as header row**, `w:tblHeader` (3%): only for the first rows of the table without a gap.
- Both in `w:trPr`, direct or from a table style.

## Not in the file
- When a row moves whole, when it splits, and where each cell splits; whether each part keeps the row's margins and borders.
- Word starts a row that can't split on a new page; what is too long is cut off (Microsoft's note; our notes say mode 15 splits it).
- Which paragraphs' "keep with next" and "page break before" count for a row, and what a page break inside a cell does (our notes: first paragraph of the first cell; nothing).
- When repeated headers are left out (no room, can't split, only headers).
- What may stand past the bottom margin: last line, closing border, trailing space.
- Which border closes the page and opens the next.
- No page number or count in the file tells where the table broke; saved break marks are only a hint.

## Where it can be set
Row, table style, conditional style.

## Works together with
- 23: widow control, keep lines together, keep with next, page break before, in and around tables. [29](29-row-heights.md): at least and exact rows. [30](30-cell-margins.md): margins at the cut, vertical alignment, spacing between cells. [31](31-merged-cells.md): merges over the cut. [32](32-table-borders.md), [33](33-cell-shading.md). [36](36-nested-tables.md): inner tables split inside outer rows. [38](38-turned-text.md): turned cells can't split between lines the same way.
- [40](40-sections-breaks.md): table before or after a section or page break. [41](41-headers-footers.md): room on the page. [42](42-columns.md): column instead of page, balancing. [45](45-line-grid.md). [47](47-notes.md): notes referred to in a row that splits or moves. 48 to 50: pictures and floating objects in cells. 20, 21: spacing at the cut.
- 2, 3: modes; `doNotBreakConstrainedForcedTable`, `splitPgBreakAndParaMark`, `suppressSpBfAfterPgBrk`, `suppressSpacingAtTopOfPage`.
- 22 paragraph borders at the cut; 16 divided words at the cut. 27 numbers in repeated headers and split rows. Also 34, 37, 44, 46, 55, 58, 59, 60, 71, as their entries say.

## Extremes
- A row taller than one, two, ten pages; one line taller than a page; a picture taller than a page; page body lower than one row.
- Header rows taller than the page, all rows headers, header rows that split, that contain notes, fields (page number), a merged cell reaching into the body.
- 1-row table; 1000 rows; first row at the page bottom; table right at the page top; two tables in a row; a cut exactly at the border's thickness.
- Cells with many short paragraphs beside one long paragraph; hidden rows at the cut.
- Places: body, columns, text box and note (can they break at all), header taller than the page. Modes 15 to 11.

## Questions for step 2
1. What is the exact test whether a row, or a part of it, fits: which margins, borders and spacing count?
2. What does each cell of a split row keep: lines per page under widow control, keep lines, keep with next, in each mode?
3. What happens in each mode to a can't-split row taller than a page, started at the top or mid-page?
4. When exactly is a repeated header left out? (Three misses are open in our notes.)
5. Which header rows repeat if one in the middle isn't marked, is hidden, or can't fit?
6. Which paragraphs' keep with next hold rows together, and how long a chain gives up?
7. How do an `atLeast` height, vertical alignment and merges behave over the cut? What if only some rows of a merge may not split?
8. How do nested tables, pictures and floating objects in a cell split or move?
9. Where do notes go when their row is split or moved?
10. How does a table break across columns and in balanced columns?
11. What is drawn at the cut for every border and shading setting, with cell spacing too?
12. Does space before or after a paragraph stay at the top of the new page inside cells, in each mode?
13. Do fields (page number, style reference) in a repeated header change on each page? Does a list number in it count once or on every page?
14. What does `doNotBreakConstrainedForcedTable` change for a row that reaches a floating table or is taller than the page: does it split or start below, and is its end cut off?
