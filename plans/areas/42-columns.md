# 42. Columns
Text in several columns, breaks between them and evening out their lengths.

## Settings
- **Columns**, `w:cols` (4% of documents have more than one):
  - `w:num` 1 to 45; absent: 1.
  - `w:equalWidth` `on`, `off` (2%); absent: on.
  - `w:space`: gap in twips between equal columns; absent: 720.
  - `w:sep`: line between columns, `on`, `off`; absent: off.
- **Each column**, `w:col`: `w:w` width (Word requires it), `w:space` gap after it, absent 0. With unequal widths `w:num` must equal the number of `w:col`.
- **Old option** `w:cachedColBalance` (304 files): the standard says a paragraph with lines of different height then counts as a single line when columns are evened out.
- **Column break**, `w:br` `w:type` `column` (1%).
- **Order from the right**, `w:bidi` of the section.
- Dialog: One, Two, Three, Left, Right; number, width and spacing, equal width, line between, "start new column". Smallest column width in the dialog is 0.5 in.

## Not in the file
- Balancing at a continuous section end: which height Word tries, what goes into which column, what widow control and keep with next do to it. The last section of a document isn't balanced.
- Rounding of equal widths; who gets leftover twips.
- The separator: thickness, colour, height (longest column or page), whether it stands beside an empty column.
- How notes are laid out under columns.

## Where it can be set
Per section only.

## Works together with
- [39](39-paper-margins.md) width, text direction. [40](40-sections-breaks.md) continuous sections, `nextColumn`. [47](47-notes.md) notes per column or own number of columns. [44](44-line-numbers.md) numbers beside each column. [35](35-tables-across-pages.md), [37](37-floating-tables.md). 24, 49, 50: objects measured from the column and reaching over several. 23. 20, 21 spacing at a column top. [45](45-line-grid.md). [46](46-page-vertical-alignment.md). [61](61-tracked-changes-comments.md).
- 2, 3: `noColumnBalance`, `suppressSpBfAfterPgBrk`, `splitPgBreakAndParaMark`.
- Also 15, 16, 17, 18, 19, 22, 28, 41, 43, 48, 55, 59, 64, 66, as their entries say.

## Extremes
- 45 columns; column narrower than a letter; gap 0; gap wider than the text area; widths that add up to more or less than the page; `w:num` different from the number of `w:col`; equal columns with `w:col` also written; `w:space` on the last `w:col`; a table or an indent that reaches into the next column.
- Column break with one column, in the last column, twice in a row, first and last in a section, in cell, header, text box.
- Balanced: 1 line in 3 columns; one long paragraph; a table; a picture taller than others; headings kept with next; notes; several short balanced sections on a page; balancing over two pages.
- Modes 15 to 11.

## Questions for step 2
1. How many lines go into each of 2 and 3 columns, for 1 to 10 lines of equal and of different height, in each mode, with and without `w:cachedColBalance`?
2. Is balancing done when the next section starts on a new page or has the same or another number of columns, and on the last page of a section of several pages?
3. What does a column break change in balancing?
4. Where exactly is the line between columns: place, thickness, length, colour?
5. How are equal widths rounded, and what gives when the sum doesn't fit?
6. → [21](21-space-before-after.md), question 2.
7. What does a column break do in a one-column section and in places where columns don't exist?
8. How do floating objects, tables and notes change the height of balanced columns?
9. Do unequal columns get balanced by height or by lines?
10. What does Word do with numbers and widths out of range?
11. Do right-to-left sections mirror unequal widths?
