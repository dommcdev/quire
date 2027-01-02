# 32. Borders and where they join
Lines around and inside tables, which of two neighbours wins, and the drawing of corners. Paragraph borders are 22, page borders [43](43-page-borders-background.md).

## Settings
Shared type: `w:CT_Border/`.
- **Table borders**, `w:tblBorders` (36%): `w:top`, `w:left` or `w:start`, `w:bottom`, `w:right` or `w:end`, `w:insideH`, `w:insideV`. Also in a row exception, `w:tblPrEx`.
- **Cell borders**, `w:tcBorders` (26%): the same sides, `w:insideH`, `w:insideV`, and the diagonals `w:tl2br`, `w:tr2bl` (0.3%).
- **Style**, `w:val`: `nil`, `none`, `single`, `thick`, `double`, `dotted`, `dashed`, `dotDash`, `dotDotDash`, `triple`, `thinThickSmallGap`, `thickThinSmallGap`, `thinThickThinSmallGap`, `thinThickMediumGap`, `thickThinMediumGap`, `thinThickThinMediumGap`, `thinThickLargeGap`, `thickThinLargeGap`, `thinThickThinLargeGap`, `wave`, `doubleWave`, `dashSmallGap`, `dashDotStroked`, `threeDEmboss`, `threeDEngrave`, `outset`, `inset`. The art borders of [43](43-page-borders-background.md) are allowed by the format too. Diagonals print as a single line, except dotted, dashed, dashSmallGap, dotDash, dotDotDash and double.
- **Thickness**, `w:sz`, eighths of a point, 2 to 96 (art borders: whole points, 1 to 31); absent: 0. Word's dialog offers ¼, ½, ¾, 1, 1½, 2¼, 3, 4½ and 6 pt, fewer for some styles.
- **Distance**, `w:space`, points 0 to 31: meant for paragraphs and pages; effect in tables to measure.
- **Colour**: `w:color` (`auto` or RGB), `w:themeColor`, `w:themeTint`, `w:themeShade`. Tint wins when both are written. Absent: auto.
- **Shadow**, `w:shadow`, and **frame**, `w:frame`: on, off.
- **Space between cells**, `w:tblCellSpacing`: nonzero shows every cell's borders and the outer border separately.

## Not in the file
- Who wins at a shared edge. Microsoft's rule: `none` lets the other through, `nil` removes both; then weight = width × number of the style (single 1, thick 2, double 3, dotDash 8 … inset 27; dotted and dashed weigh 1); then the list order; then the darker colour by three formulas; then reading order. `none` and omitted borders are looked up further: table style, row exception, table.
- How lines meet: corners, crossings, T-pieces, double and compound lines, where thicknesses or colours differ.
- Dash lengths and their phase, wave shapes, 3-D colours, the meaning of `auto` on dark shading.
- Where a line stands on the edge (inside, centred, outside), its thickness in printer dots, and how Word cuts it into pieces.
- Borders at a page cut and under repeated header rows.

## Where it can be set
Cell, conditional style (all 13 conditions), table style, row exception, table, default table style. Whole-table cell borders in a style are not allowed (Microsoft's note).

## Works together with
- [28](28-table-widths.md), [29](29-row-heights.md): thickness takes width and height and moves the table edge. [30](30-cell-margins.md): spacing and margins. [31](31-merged-cells.md): borders of continuation cells and between uneven rows. [33](33-cell-shading.md): shading ends at the line. [34](34-table-styles.md). [35](35-tables-across-pages.md). [36](36-nested-tables.md), [37](37-floating-tables.md): edges round from their own origin. [38](38-turned-text.md): do sides turn with the text. [61](61-tracked-changes-comments.md): inserted cells. 22: paragraph borders beside cell borders. 25: theme colours. 64: left and right in right-to-left tables.
- 3: `printColBlack`, `useSingleBorderforContiguousCells`.
- Also 02, 43, 49, 70, 71, 72, as their entries say.

## Extremes
- Every style at 2 and 96, and outside: 0, 1, 97, 255; `nil` and `none` with a size and colour; attributes missing; an unknown style name.
- Thick lines in very narrow columns and low rows; borders thicker than margins; only one side of one cell; only diagonals, both diagonals, in merged and turned cells.
- Every pair of styles, widths and colours at one edge; four different borders at one crossing; neighbours in rows with different cell edges; first, last and uneven rows; two tables directly after each other.
- White, black, auto and theme colours. Modes 15 to 11. Places: nested, floating, header, text box.

## Questions for step 2
1. Does Microsoft's conflict rule hold for all 25 styles, every thickness and colour? Our notes found cases where it seemed not to.
2. In which order do cell, conditions, style, exception and table count, for each side, and does `nil` or `none` stop the search?
3. What does each style look like: number of lines, gaps, dash lengths, wave, colours of the 3-D ones, at each thickness?
4. How much room does each style take in width and height, and how is it rounded?
5. Who owns the point where lines meet, for 2, 3 and 4 lines with different style, width and colour?
6. Where does Word cut lines into pieces: at crossings, merged cells, changes of width or colour, page cuts? (It decides single pixels.)
7. What do `w:space`, `w:shadow` and `w:frame` do in a table?
8. What do art borders in a cell print?
9. Do `w:insideH` and `w:insideV` in `w:tcBorders` ever show outside a style?
10. How do borders behave with cell spacing, where the sources contradict each other?
11. How are diagonals drawn: ends, overlap with borders and shading, in split rows?
12. What changes at a page cut: which border closes the page and opens the next, its thickness, its corners?
13. Which colour does `auto` take on dark shading, or on a dark page background?
14. What do `printColBlack` and `useSingleBorderforContiguousCells` change?
15. Do left and right swap in right-to-left tables in every mode, for `w:left` and for `w:start`?
