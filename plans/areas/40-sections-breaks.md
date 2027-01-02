# 40. Sections and breaks
Where a section, a page or a column of text ends and what follows. What a section then sets is in 39 and 41 to 47; column breaks and balancing are [42](42-columns.md).

## Settings
- **Body**, `w:document`, `w:body`: a page or column of text comes from here; type `w:CT_Body/`.
- **Section end**, `w:sectPr` inside a paragraph's settings; several sections in 11% of documents. Word doesn't accept it in tables, headers, footers, notes, comments and text boxes.
- **How the section starts**, `w:type` `w:val`: `nextPage`, `continuous` (5%), `evenPage`, `oddPage` (0.2%), `nextColumn`. It describes the start of the section that carries it. Absent: next page. Word requires the value.
- **Break in text**, `w:br` `w:type` `page` (16%); with other values or none it is a line or column break (15, [42](42-columns.md)).
- **Saved page ends**, `w:lastRenderedPageBreak`: where Word broke last time; only a hint.
- **Collapsed heading**, `w15:collapsed` in a paragraph's settings: text under it is folded away; on, off. Word's option "Expand all headings when opening a document" is off in a new installation ([74](74-print-and-view-options.md)).
- Dialog: Breaks (Page, Column, Text Wrapping; Next Page, Continuous, Even Page, Odd Page), Page Setup > Layout > Section start.

## Not in the file
- Blank pages that Word inserts for even and odd starts: they have no header and don't exist as content.
- A continuous section becomes a new page when paper size, direction or other settings differ; which ones.
- On a page with several sections the first one decides header, footer, page number and borders; which settings wait for the next page.
- Where the paragraph mark behind a page break goes: same page or next, by mode.
- Height of an empty paragraph that only holds the section end, and when it's dropped.
- Whether text goes on in the same paragraph after the break with its spacing and numbering.

## Where it can be set
Sections per paragraph and at the end of the body; page breaks anywhere in body text; "page break before" in paragraphs and styles is 23.

## Works together with
- [39](39-paper-margins.md), [41](41-headers-footers.md), [42](42-columns.md), [43](43-page-borders-background.md), [44](44-line-numbers.md), [45](45-line-grid.md), [46](46-page-vertical-alignment.md), [47](47-notes.md), [58](58-page-numbers-dates-fields.md) page number restart. 23 widow control and keep with next around breaks. 20, 21: space before at a page top, after a break. 27: numbering goes on. [35](35-tables-across-pages.md), [37](37-floating-tables.md): tables and floating objects near a break; break inside a table. 24, 49. [61](61-tracked-changes-comments.md): deleted breaks and section marks. 14: hidden breaks.
- 2, 3: `splitPgBreakAndParaMark`, `suppressSpBfAfterPgBrk`, `suppressSpacingAtTopOfPage`, `suppressTopSpacing`, `noColumnBalance`, `convMailMergeEsc`.
- Also 50, 59, 60, 71, as their entries say.

## Extremes
- Break as first and last thing of the document, of a paragraph, of a section; two and three breaks in a row; a break followed only by spaces; page break directly before a section break, after "page break before".
- Empty section; section of only a floating object; 100 sections; five continuous sections on one page.
- Even or odd start on a page that already is so; odd start as the first section; with page numbers restarting at an even number.
- Break inside a cell, header, note, text box, frame, field result, hyperlink, content control, hidden text, tracked deletion, equation; in the middle of a justified line.
- `w:type` unknown, missing; `nextColumn` without columns; section of other paper size and `continuous`.
- Modes 15 to 11 and none.

## Questions for step 2
1. Which differences turn a continuous section into a new page, and which are postponed?
2. Which settings of two sections on one page come from the first, which from the last (notes, borders, header, line numbers, grid, margins)?
3. → [21](21-space-before-after.md), question 2.
4. → [23](23-page-breaks.md), question 4.
5. → [23](23-page-breaks.md), question 6. Also in field results, links, content controls and equations.
6. When is the paragraph with the section end given no height?
7. How does `nextColumn` act with other columns before, or none?
8. Is an inserted blank page printed, counted, numbered, bordered, in the PDF too?
9. → [14](14-symbols.md), question 8.
10. → [17](17-alignment.md), question 3.
11. Does text of a continuous section go around an object anchored in the section before it on the page, and does a note of the first section take room from the second?
12. How tall may the last empty line of a page be before Word starts a new page?
