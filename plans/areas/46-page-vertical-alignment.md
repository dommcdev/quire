# 46. Vertical alignment of a page
Placing the text of a page at the top, middle or bottom, or spreading it. Cells are [30](30-cell-margins.md), shapes 55.

## Settings
- **Vertical alignment**, `w:vAlign` `w:val` in a section (0.2%): `top`, `center`, `both` (spread), `bottom`. Absent: top.
- Dialog: Page Setup > Layout > Vertical alignment: Top, Center, Justified, Bottom.

## Not in the file
- With `both`, where the extra space goes (between paragraphs or lines) and which pages are left alone. The standard says only full pages are spread.
- Sections sharing a page with different alignment are all set to top (Microsoft's note).
- Rounding of the offset.

## Where it can be set
Per section.

## Works together with
- [39](39-paper-margins.md) and [41](41-headers-footers.md) the area; [40](40-sections-breaks.md) breaks and shared pages; [42](42-columns.md) columns; [47](47-notes.md) notes stay below; [45](45-line-grid.md); [37](37-floating-tables.md), 49 and 50 objects anchored to moved text; 23; [35](35-tables-across-pages.md) tables in spread pages; [43](43-page-borders-background.md).
- 22 space inside joined boxes on spread pages. Also 21, 44, as their entries say.

## Extremes
- One line, an empty page, a full page, a page one line short; text too tall; last page; page ended by a break; page with one paragraph; a table or a picture only; several columns of different lengths; page with notes; turned text.

## Questions for step 2
1. Which height is centred: with the last paragraph's space after, the empty last paragraph, notes?
2. With `both`, does the extra space go between paragraphs only, or also between lines, table rows and inside joined borders? How full must the page be?
3. Which pages does `both` leave at the top: last page, before a page break, before a section break?
4. Are columns moved together or each for itself?
5. Do floating objects move with the text, and those measured from the page not?
6. What if two sections on a page have the same alignment?
7. Does a tall header change the centre?
8. Does space before count at the top of a centred page?
