# 41. Headers and footers
Text repeated at the top and bottom of pages: which one prints on which page and how it pushes the body. Page numbers inside them are [58](58-page-numbers-dates-fields.md); pictures and watermarks 48 to 57.

## Settings
Shared types: `w:CT_HdrFtr/` (content), `w:CT_HdrFtrRef/` (reference).
- **Header and footer content**, `w:hdr` (30%), `w:ftr` (36%): any paragraphs, tables (6%), content controls, pictures (23%).
- **Which one**, `w:headerReference`, `w:footerReference` with `w:type` `default`, `first`, `even` and `r:id` of the part. Missing: taken from the previous section; in the first section none.
- **Different first page**, `w:titlePg` (11%), on or off (`w:val`), per section. If the first page's header is missing, the previous section's first header is used; in the first section it stays empty.
- **Different odd and even pages**, `w:evenAndOddHeaders` (2%), whole document. The page number decides what is odd, including the number the section starts with.
- **Distance from the paper edge**, `w:pgMar` `w:header`, `w:footer`: 0 to 31680 twips. Required by the format; missing: to measure.
- A negative top or bottom margin lets header and body overlap ([39](39-paper-margins.md)).

## Not in the file
- A tall header pushes the body down, a tall footer pushes it up: by what exactly, with last paragraph's spacing, borders, tables, floating objects.
- Limit: how far a header may grow before text has no room, and whether it's cut.
- On a page with several sections, which section's header prints.
- Fields in a header are worked out for each page (page number, style reference, section pages), so its height can change from page to page.
- The on-screen dimming isn't printed.

## Where it can be set
Per section and page kind. Default styles Header and Footer bring tab stops at centre and right that don't follow the real margins.

## Works together with
- [39](39-paper-margins.md) margins, mirror, gutter. [40](40-sections-breaks.md) continuous and even or odd sections. [42](42-columns.md) headers never have columns. [43](43-page-borders-background.md) border around header or not. [44](44-line-numbers.md) no line numbers. [45](45-line-grid.md) does the grid count. [46](46-page-vertical-alignment.md). [47](47-notes.md) notes not allowed. [37](37-floating-tables.md), 24, 49, 50: floating things in headers and whether body text wraps round them; 57: watermarks. [58](58-page-numbers-dates-fields.md), [59](59-contents-references-captions-indexes.md). [60](60-forms-content-controls.md). [61](61-tracked-changes-comments.md). 
- 3: `printBodyTextBeforeHeader`, `suppressTopSpacing`, `layoutRawTableWidth`.
- 52 one picture on every page: stored once?; 21 space at a header's ends. 48 a tall picture pushes the body. Also 16, 19, 23, 35, 54, 55, 66, 71, 74, as their entries say.

## Extremes
- Empty header; header of one empty paragraph; header taller than half the page, than the page; header with only a floating picture behind or beside the text, or only a frame.
- Distance 0, larger than the margin, larger than the page; negative top margin.
- First section of one page with all three kinds; section starting mid-page with its own header; section of zero pages; three sections all inheriting; even header with only page 1; inserted blank page.
- Sections starting with page number 0, 2 or an even number; `w:titlePg` with a continuous section.
- References to a missing part, two references of one kind, unknown kind.
- Modes 15 to 11.

## Questions for step 2
1. Where does the body start for a header of any height: which spacing, border and last mark count, and is there a smallest gap?
2. Do floating pictures, frames, text boxes and floating tables in a header push the body, in each mode?
3. Where does a footer's first line stand when it grows, and how are footer and notes stacked?
4. When header and footer leave no room: is some height kept for the text, do they overlap, are they cut, or does the text move on?
5. Which section's headers and distances count on a page with several sections?
6. Which kind prints on a first page that is also even; on a continuous section's first page? Is a first or even header passed on over a section that never shows one?
7. Is the height worked out per page when a field changes its length?
8. Is the space before the first header paragraph kept?
9. What do the missing distances mean?
10. Does a negative margin differ from a positive one in anything else, such as [43](43-page-borders-background.md) or notes?
11. Does body text wrap round header objects?
12. Does the header of a turned section ([39](39-paper-margins.md)) turn too?
