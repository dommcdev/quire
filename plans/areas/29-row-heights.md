# 29. Row heights
How tall a row is and where its text starts. Splitting over pages is [35](35-tables-across-pages.md), vertical alignment [30](30-cell-margins.md).

## Settings
- **Row height**, `w:trHeight`: `w:val` in twips, 0 to 31680 (22 in); `w:hRule` `auto` (content decides), `atLeast` (35% of documents), `exact` (4%). Rule absent: read as `atLeast`. Value absent or 0: automatic; Microsoft says `exact` must not have 0.
- **Hidden row**, `w:hidden` in `w:trPr`: the standard says it hides the mark at the row's end, and the row only goes when all its text is hidden too. Ignored in table styles.
- **Ignore the end-of-cell mark**, `w:hideMark`: an empty cell doesn't hold the row open, so a row can become very thin. Counts only when every cell in the row is empty or set so; not allowed in styles.
- **Row**, `w:tr` with `w:trPr`.

## Not in the file
- The natural height: tallest cell, from lines, paragraph spacing, margins, borders. An exact row grows by the largest bottom margin of its cells (Microsoft's note).
- Whether all cells of a row start their text at the same height, and which border and margin set it.
- The cell's last paragraph mark has a font and size of its own and sets the height of an empty cell.
- Clipping of text taller than an exact row, and which lines are left out altogether.
- Rounding of row positions to twips and printer dots.
- Smallest row height; the empty paragraph Word needs after a nested table.

## Where it can be set
Direct on the row only. Table styles may not hold `w:trHeight`. The content's spacing may come from styles, table styles and document defaults.

## Works together with
- [30](30-cell-margins.md) margins, spacing between cells, vertical alignment; [32](32-table-borders.md) thickness of top and bottom borders; [31](31-merged-cells.md) cells merged down stretch the last row; [38](38-turned-text.md) turned text makes height depend on width; [36](36-nested-tables.md).
- 20, 21: line spacing, space before and after, contextual and automatic spacing at the cell's edges. 23: widow control. [45](45-line-grid.md): grid in cells, `adjustLineHeightInTable`, `doNotSnapToGridInCell`. 48: inline pictures. 49, 50: floating objects anchored in a cell, and "lay out in cell". [47](47-notes.md): note references.
- 3: `layoutTableRowsApart`, `noExtraLineSpacing`, `noLeading`, `suppressTopSpacing`, `suppressBottomSpacing`, `allowSpaceOfSameStyleInTable`, `truncateFontHeightsLikeWP6`, `spacingInWholePoints`.
- 22 borders of paragraphs in the row's height. 28 column width decides the lines, so the height. Also 14, 33, 35, 58, as their entries say.

## Extremes
- 0, 1, 20 twips, 31680, more; exact lower than one line, than the margins, than the borders; at least taller than the page.
- Empty cells with 1 pt and 72 pt marks; hidden text only; only a picture; only a floating object; only a nested table; a hidden row between visible ones, as first, last and only row.
- Cells with different top margins, borders, fonts and spacing in one row.
- Places: body, header, footer, footnote, text box, nested, floating, several columns. Modes 15 to 11 and none.

## Questions for step 2
1. Which parts count in the height of an `atLeast` and an `exact` row: top border, top margin, bottom margin, cell spacing, bottom border?
2. When the cells' bottom margins and borders differ, how are they combined (an open miss in our notes)?
3. Does a missing `w:hRule` equal `atLeast` in all modes and in `.doc`?
4. What exactly is clipped in an exact row: text, pictures, floating objects, underlines, borders, nested tables? When is no text printed?
5. Is space before the first and after the last paragraph kept in every mode, and for automatic and contextual spacing?
6. How high is a row with `w:hideMark` in one cell, in all, with borders, margins, a row height?
7. Does a hidden row vanish with its borders, its merged cells and its place in banding? Does "print hidden text" bring it back? What if only its text is hidden, or only the row and not the text?
8. → [45](45-line-grid.md), question 8.
9. How do floating objects and wrapped text inside a cell change the row height?
10. What is the largest row Word lays out, per mode?
11. What happens with an exact row and turned text, an equation, or a footnote reference?
12. Do spacing, borders and numbers of the paragraphs in continuation cells of a merge count in the row's height, above all when a row has no other cells?
