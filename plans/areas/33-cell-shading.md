# 33. Cell shading
Background colours and patterns of cells and tables. Paragraph and text shading are 22 and 12.

## Settings
- **Shading**, `w:shd` on a cell (16% of documents shade tables), a table, a row exception (`w:tblPrEx`), or a style:
  - **Pattern**, `w:val`: `nil`, `clear`, `solid`, `horzStripe`, `vertStripe`, `reverseDiagStripe`, `diagStripe`, `horzCross`, `diagCross`, `thinHorzStripe`, `thinVertStripe`, `thinReverseDiagStripe`, `thinDiagStripe`, `thinHorzCross`, `thinDiagCross`, `pct5`, `pct10`, `pct12`, `pct15`, `pct20`, `pct25`, `pct30`, `pct35`, `pct37`, `pct40`, `pct45`, `pct50`, `pct55`, `pct60`, `pct62`, `pct65`, `pct70`, `pct75`, `pct80`, `pct85`, `pct87`, `pct90`, `pct95`. Required; absent: to measure.
  - **Background**: `w:fill` (`auto` or RGB), `w:themeFill`, `w:themeFillTint`, `w:themeFillShade`.
  - **Pattern colour**: `w:color` (`auto` or RGB), `w:themeColor`, `w:themeTint`, `w:themeShade`.
  - A theme colour beats the written one; tint beats shade when both are there.
- Table-level shading shows only in the space between cells (Microsoft's note). A cell without shading looks to the table style, not to the table.

## Not in the file
- The shaded rectangle: up to the middle or the edge of each border, and how it rounds; the second rectangle Word paints behind the content.
- How patterns are drawn: tiles in printer dots, percent as dots or as a mixed colour.
- Text in `auto` colour turns white on dark shading.
- Order of painting: shading, pictures behind text, borders, highlight, text.

## Where it can be set
Cell, conditional style, table style, row exception, table.

## Works together with
- [32](32-table-borders.md) edges; [30](30-cell-margins.md) cell spacing; [29](29-row-heights.md), [35](35-tables-across-pages.md) height of each part of a split row; [31](31-merged-cells.md) merged cells take the first cell's shading or their own; [34](34-table-styles.md) bands; [43](43-page-borders-background.md) page background; 49 objects behind text: shown or covered by shading; [61](61-tracked-changes-comments.md) colours of inserted and deleted cells; 22 paragraph shading over cell shading; 11 automatic text colour; 25 theme colours.
- Print option "print background colours and images": whether cell shading depends on it.
- Also 12, 36, 57, as their entries say.

## Extremes
- `solid` without a colour; `clear` with only a pattern colour; `nil` over a shaded style; `auto` over a shaded style; small letters or wrong length in an RGB value; every theme colour with tint and shade 00, 80 and FF.
- Shading in a row of exact height, hidden row, empty cell, column narrower than its borders, turned cell, uneven row, skipped columns, nested table over the outer cell's shading.
- Every pattern on a tiny cell and across a page cut.

## Questions for step 2
1. Exactly which rectangle is painted for each border style, width and mode?
2. Are patterns drawn as on paragraphs ([22](22-paragraph-borders.md), question 8), and where do they start in a cell?
3. In which order do cell, conditions, style, exception and table shading apply, and do `nil` and `auto` stop the search?
4. Does automatic text on a cell follow [11](11-lines-and-colour.md), question 4, with patterns, style shading and the cell around a nested table?
5. Does shading hide a floating object behind the text, and a watermark?
6. What is painted in cell spacing, skipped columns and the finished cells of a split row?
7. Which shading does a cell merged down show on each row and page?
8. How are theme tint and shade worked out and rounded?
9. Does the print option for background colours change cells?
