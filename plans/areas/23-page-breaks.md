# 23. Page-break rules: widows, keep together, keep with next
Where a page or column ends between and inside paragraphs, and manual breaks. Rows: 35. Sections: 40. Notes: 47. Columns: 42.

## Settings
All are on or off (`w:val`).
- **Widow control** `w:widowControl` (on 91%, switched off 28% of documents): on if absent. Microsoft: ignored in tables.
- **Keep lines together** `w:keepLines` (9%); Microsoft: ignored in tables.
- **Keep with next** `w:keepNext` (23%).
- **Page break before** `w:pageBreakBefore` (1%).
- **Page break** `w:br` `w:type` `page` (16%); `column` and `textWrapping` are 42 and 15. U+000C in the text of old files.
- **Mark goes to the next page** `w:splitPgBreakAndParaMark` (304 files).

## Not in the file
- **What fits:** the line's rise and fall, what may hang into the margin (space after, extra of multiple spacing), tolerance.
- Order in which rules are given up when they can't all be kept; chains of `w:keepNext` longer than a page; fewest lines on each side.
- What is left of space before at the new page's top (21).
- A break at the start, in the middle or at the end of a paragraph; two in a row; in a paragraph without other text; the empty page.
- Looking ahead: notes, floating objects and tables change how much room there is.
- Background repagination: results don't depend on it, presumably. `w:lastRenderedPageBreak` is only a record.

## Where it can be set
Direct, paragraph style, defaults, table style. Breaks in runs.

## Works together with
Mode (2): 11, 12 and 14 treat keep with next and space at the top another way. Line spacing (20), footnotes (47), floating objects (50), frames (24), tables (35: keep with next on rows), columns and their balance (42), sections (40), vertical alignment (46), borders (22), hyphenated last lines (16), hidden paragraphs (14), headers that grow (41), line grid (45), pictures in line.

Also 17, 21, 27, 29, 37, 39, 49, 55, 58, 60, 61, 66, 71, as their entries say.

## Extremes
Page lower than one line; paragraph of 1, 2, 3 and 300 lines; 100 paragraphs all kept with the next; kept with a table, a section break, the document's end or a page break; a picture as tall as the page and a bit more; breaks in cells, headers, notes, boxes, frames and columns; a page that is full to the last unit.

## Questions for step 2
1. Exactly what part of a line must fit, in each mode and for each line-spacing rule?
2. In which order are widow control, keep lines and keep with next given up, and when?
3. How does keep with next work before a table, in rows, before a frame, a hidden paragraph, an empty one, one with `w:pageBreakBefore`, and in columns?
4. What does a page break do by its place in the paragraph, with each mode and `w:splitPgBreakAndParaMark`?
5. When do two breaks, or `w:pageBreakBefore` after a break, give an empty page? What does it do on the first paragraph of the document or a section, and in the first of two columns?
6. What do breaks do in cells, notes, headers, boxes and frames?
7. How do the rules work on a page with footnotes or objects anchored lower down?
8. Does widow control count lines of two, and what about three-line paragraphs, pictures, and lines beside objects?
9. Do widow control, keep lines, keep with next and what may hang into the margin work the same on the last page or column: of the document, before a new page, before a continuous section?
10. After a break in the middle of a paragraph, what acts again on the new page: first-line indent, number, space before, borders? And what do hidden text or an anchor there leave behind?
