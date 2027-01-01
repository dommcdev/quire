# 21. Space before and after
Distance between paragraphs and at the edges of pages, cells and boxes. Line height: [20](20-line-spacing.md).

## Settings
- **On `w:spacing`**, twips 0 to 31680: `w:before` (36% of documents), `w:after` (59%).
- **In lines** `w:beforeLines`, `w:afterLines`: hundredths of a line; not zero beats twips, by Microsoft's notes also from a lower level.
- **Automatic, as in web pages** (10%) `w:beforeAutospacing`, `w:afterAutospacing`: notes found 14 pt, with many exceptions.
- **Not between paragraphs of one style** `w:contextualSpacing` (16%).
- **Old options:** `w:doNotUseHTMLParagraphAutoSpacing` (79), `w:allowSpaceOfSameStyleInTable` (303), `w:suppressSpBfAfterPgBrk`.
- **Divisions from web pages** ([18](18-indents.md)): `w:divId` `w:val`, `w:div`, `w:divs`, `w:divsChild`, `w:webSettings`, `w:id`, `w:blockQuote`, `w:bodyDiv`, `w:marTop`, `w:marBottom`, `w:marLeft`, `w:marRight`.

## Not in the file
- The larger of two neighbours counts, or their sum. Which cases add instead.
- Top of a page, column, cell, box, header, note and frame; after each kind of break; first paragraph of the document; bottom of a page, where it may hang out.
- Before and after tables, floating tables, frames, hidden paragraphs, empty ones, section ends.
- A "line" for `w:beforeLines`: 12 pt, the grid's pitch or the font's line.

## Where it can be set
Direct, paragraph style, defaults, table style with conditions. Numbering levels don't count, by Microsoft's notes.

## Works together with
Neighbour's style (contextual), lists (automatic spacing vanishes between items), borders and shading: whether space is inside the box (22), page ends (23), grid (45), cells' margins and rows (29, 30), columns' balance (42), page's vertical alignment (46), line numbers, mode: space at a page's top.

14 space of hidden paragraphs. 26 space between bulleted items. Also 15, 20, 24, 34, 35, 38, 40, 41, 47, 49, 50, 55, 60, 61, 66, 70, as their entries say.

## Extremes
0, 1, 31680 and beyond, −1; more than a page; automatic together with twips, lines and contextual; contextual on one side only; first, last and only paragraph of everything; ten empty paragraphs; lists of two kinds side by side; a hidden paragraph between two of one style.

## Questions for step 2
1. When does the larger count, when the sum, in every mode and place?
2. What's left of the space at the top of pages, columns, cells, boxes, headers and notes, after each kind of break and in each mode?
3. How high is automatic spacing, and where does it vanish? Are the earlier notes right in text boxes, frames, notes and between lists?
4. When are two styles the same for `w:contextualSpacing`: linked, based on, none given, hidden paragraph or table between? And when only one side has it?
5. What is a line in `w:beforeLines`, with and without grid? What does zero do to an inherited value?
6. Does the space before or after stay at tables' and frames' edges?
7. What does each of the three old options change, in each mode: automatic spacing, contextual spacing in cells, space before and after a page break?
8. Is space outside or inside borders and shading, and between two shaded paragraphs?
