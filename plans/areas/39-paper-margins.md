# 39. Paper size, margins, mirrored and book pages
Size and direction of the sheet, the space around the text, and printing two or more pages on a sheet. Distance of header and footer is [41](41-headers-footers.md), borders on the page [43](43-page-borders-background.md).

## Settings
Shared types: `w:CT_Rel/` (`r:id`), `w:CT_NonNegativeShort/` (`w:val`).
- **Section**, `w:sectPr`: holds all page settings; one inside the last paragraph of each section, the final one at the end of the body. Absent altogether: Word's own page size and margins, to measure.
- **Paper size**, `w:pgSz`: `w:w`, `w:h` in twips (also with a unit), up to 31680 (22 in) and at least the margins plus columns. A4 72%, Letter 24%, other 3%. Absent: 12240 × 15840 to be checked.
  - `w:orient` `portrait` or `landscape` (6%); width and height are already swapped in the file.
  - `w:code` 0 to 118: the printer's paper number (1 Letter, 5 Legal, 8 A3, 9 A4, 11 A5, and so on).
- **Margins**, `w:pgMar`: `w:top`, `w:bottom` −31680 to 31680; negative = fixed, a tall header doesn't push the text. `w:left`, `w:right` 0 to 31680. `w:gutter` 0 to 31680 (0.3%). All are required by the format; missing: to measure.
- **Gutter on the right**, `w:rtlGutter` (section): on, off. **Gutter at the top**, `w:gutterAtTop` (document): on, off; not with the page arrangements below.
- **Arrangement of pages** (document, dialog "Multiple pages": Normal, Mirror margins, 2 pages per sheet, Book fold, Reverse book fold, which the reference Word doesn't offer):
  - `w:mirrorMargins` (0.4%): left means inside, right outside.
  - `w:printTwoOnOne`: each sheet is halved into two pages.
  - `w:bookFoldPrinting` (0.4%), `w:bookFoldRevPrinting`; `w:bookFoldPrintingSheets` `w:val`: pages per booklet, a multiple of 4 ("Sheets per booklet": Auto, All, 4, 8, … 40). Absent: all pages in one booklet.
- **Paper tray**, `w:paperSrc` `w:first`, `w:other`: 0 to 65535, a number passed to the printer.
- **Text direction of the section**, `w:textDirection` `w:val`: `lrTb`/`tb`, `tbRl`/`rl`, `btLr`/`lr`, `lrTbV`/`tbV`, `tbRlV`/`rlV`, `tbLrV`/`lrV`. Absent: `lrTb`. Two sections on one page can't differ.
- **Right-to-left section**, `w:bidi` in `w:sectPr` (1%).
- **Odd and even pages**, `w:evenAndOddHeaders`: makes facing pages for headers; whether it touches margins is to be measured.
- **View the file was saved in**, `w:view` `w:val`: `none`, `print`, `outline`, `masterPages`, `normal` (draft), `web`. Whether it can change a printed page is to be checked.

## Not in the file
- The printer: its smallest margins, its resolution, its paper sizes; Word may move text or warn. The reference printer's choice matters.
- Word Options and the Print pane: scale to another paper size (A4 and Letter resized automatically), pages per sheet, print on both sides, reverse order, draft quality, "print background colours and images", print drawings created in Word, print document properties on a page of their own, hidden text, markup, XML tags, field codes instead of values, only the data of a form, update fields or linked data first.
- The page size and margins Word uses when the file gives none, from its language and template.
- Rounding of page size and margins to printer dots.
- How a page is turned in the PDF when the section is landscape or its text is turned.

## Where it can be set
Per section, except the arrangement, gutter at top and facing headers, which hold for the whole document. A section's tracked old settings are in `w:sectPrChange` ([61](61-tracked-changes-comments.md)).

## Works together with
- [40](40-sections-breaks.md) which pages a section covers; mixed sizes (2%). [41](41-headers-footers.md) a tall header pushes the top margin. [42](42-columns.md) columns divide what is left. [43](43-page-borders-background.md). [44](44-line-numbers.md) stand in the margin. [45](45-line-grid.md) lines per page. [47](47-notes.md). [58](58-page-numbers-dates-fields.md) odd or even page decides the mirror side. 24, [37](37-floating-tables.md), 49: inside, outside, margins as origin. 55: turned text in shapes. 63: vertical writing. 64: right-to-left.
- [61](61-tracked-changes-comments.md): markup makes Word scale the page.
- 2, 3: `suppressTopSpacing`, `printBodyTextBeforeHeader`, `useWord97LineBreakRules`.
- 23 how many lines fit. 28 100% and autofit tables follow the text width. Also 18, 22, 46, as their entries say.

## Extremes
- Paper of 22 × 22 in, the smallest Word keeps, 0; code contradicting the size; `orient` contradicting the size.
- Margins that leave no width or height; margins beyond the printable area; 0 on all sides; negative top with a tall header; gutter wider than the page; gutter at top with negative top.
- Every arrangement with 1, 2, 3, 4, 5 and 9 pages, with sections of other sizes, with page numbers that start on an even number, with columns.
- Two-on-one and book fold with landscape or turned sections; vertical text with headers, notes, tables, pictures, columns.

## Questions for step 2
1. What page does Word use with no `w:sectPr`, no `w:pgSz`, no `w:pgMar`, or with single attributes missing?
2. Does `w:orient` change anything when it contradicts width and height? Does `w:code`?
3. What does Word do with sizes and margins out of range, or with no room left: refuse the file, cut to a limit, keep a smallest width and height for the text?
4. On which page side does mirroring start: page number, physical page, and after an inserted blank page?
5. Where does the gutter go for every mix of `w:rtlGutter`, `w:gutterAtTop`, `w:mirrorMargins`, `w:bidi`?
6. What exactly is a page for two-on-one and book fold: size, margins, rounding of the half, order of pages in the PDF?
7. How does each text direction place lines, paragraphs and tables of the body?
8. Do two sections with different direction on one page follow the first?
9. Does the paper tray or the printer's margin change the layout in the reference setup?
10. → [14](14-symbols.md), question 11.
11. How are page sizes rounded in the PDF (A4 = 11906 × 16838 twips)?
12. In a section with turned text: at which edges of the paper are headers, footers, notes, page borders and floating objects, and does their text turn too?
