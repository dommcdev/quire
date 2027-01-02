# 50. Text wrapping
How text, tables and lists go around floating objects. Where the objects stand is [49](49-floating-position.md); frames are area 24, floating tables 37.

Documents: square 8%, tight 4%, top and bottom 3%.

## Settings
**DrawingML**, a child of `wp:anchor`
- `wp:wrapNone`: in front of or behind the text.
- `wp:wrapSquare` `wrapText`, `distT`, `distB`, `distL`, `distR`, with an optional `wp:effectExtent` `l` `t` `r` `b` of its own.
- `wp:wrapTight` and `wp:wrapThrough`: `wrapText`, `distL`, `distR`, and `wp:wrapPolygon`.
- `wp:wrapTopAndBottom`: `distT`, `distB`, optional `wp:effectExtent`.
- Sides, `wrapText`: bothSides, left, right, largest.
- Outline, `wp:wrapPolygon` `edited` (true, false), one `wp:start` and two or more `wp:lineTo` with `x` `y`. Office reads them in a fixed space of 21600 × 21600, whatever the object's size; values outside it reach beyond the object.
- Distance from text, on `wp:anchor`: `distT`, `distB`, `distL`, `distR`, EMU, 0 to 4294967295. The same names on the wrap element may differ. Word's dialog gives 0 and 0.125 in by default (114300 EMU), and allows 0 to 22 in.

**VML**
- `w10:wrap` `type`: topAndBottom, square, none, tight, through. Absent = none. `side`: both, left, right, largest.
- In `style`: `mso-wrap-style` (square, none: text inside a box), `mso-wrap-mode`, `mso-wrap-distance-left`, `mso-wrap-distance-right` (absent = 9 pt in Office, 0 in the standard), `mso-wrap-distance-top`, `mso-wrap-distance-bottom` (absent = 0).
- `wrapcoords`: the outline, pairs of numbers in the same 21600 space. `o:cliptowrap`: cuts the picture by it.
- `o:gfxdata` may hold a DrawingML copy with other values.

**Paragraph and text**
- `w:br` `w:type="textWrapping"` with `w:clear` (none, left, right, all): go on below the objects. Belongs to line breaks (15) too.
- Layout options (3): `w:shapeLayoutLikeWW8`, wrap as Word 97 did; `w:doNotSuppressIndentation`, indents beside an object ([18](18-indents.md)); tables beside an object `w:layoutRawTableWidth`, `w:layoutTableRowsApart`, `w:doNotAutofitConstrainedTables`, `w:doNotBreakWrappedTables` ([28](28-table-widths.md), [37](37-floating-tables.md)).
- Text box without line or fill, wrapped tight to its text: `w:textboxTightWrap` `w:val` `none`, `allLines`, `firstAndLastLine`, `firstLineOnly`, `lastLineOnly`.

## Not in the file
- The narrowest gap that holds text, for each kind, side and mode.
- How far down a line counts as touching: space before, line height, letters or the font's box; for lines of mixed size.
- Where a line starts and ends in dots next to an object, and how alignment, justification and tabs treat each part.
- How the outline is cut by a line's band; holes and concave outlines; the outline of a turned object.
- The order in which several objects are taken into account, and what happens if text pushed down moves the anchor.
- When a word doesn't fit: next gap, next line, or below the object.
- Whether Word works out an outline itself (`edited` false) from picture transparency or shape geometry, or trusts the saved one.

## Where it can be set
Directly on the object. Insert and paste defaults in Word's options only decide new objects. For shapes, wrapping of the group counts, not of its parts.
Word's Layout dialog: In line with text, Square, Tight, Through, Top and bottom, Behind text, In front of text; wrap text on Both sides, Left only, Right only, Largest only; distance top, bottom, left, right.

## Works together with
- Everything that gives a line its width and height: indents (18), lists (27), tabs (19), alignment (17), line spacing (20), space before and after (21), line grid (45), hyphenation (16).
- Paragraph borders and shading (22): do they shrink beside an object or run behind it?
- Tables (28), nested and floating tables (37): moved beside or below as a whole. Table in a text box.
- Frames and drop caps (24), footnotes (47), columns (42), sections (40), line numbers (44), headers and footers (41: a header object reaching into the body).
- Page-break rules (23): widows beside objects, keep with next.
- Turned objects (51, 53), effects (54), groups (56): which box counts.
- Right-to-left text (64), vertical text (63). Compatibility modes (2): five or more known differences before 15.
- Also 29, 35, 43, 46, 49, 55, 57, 65, 66, 67, 68, 69, 70, as their entries say.

## Extremes
- Gap of 359, 360, 361, 1439, 1440 twips and narrower than one letter; object as wide as, wider than, or outside the column; object half in the margin.
- Objects touching a line by 1 twip from above and below; between two paragraphs, in the space between them; beside an empty paragraph.
- Two objects at one height, overlapping, one above the other; three in a row; objects of two kinds of wrapping; a frame and a picture.
- Outline with 2 points, a line, crossing itself, a hole, outside 0 to 21600, none at all; turned by 30°, 90°; flipped.
- Distances 0, absent, negative, larger than the column; different on the anchor and the wrap element.
- Anchored in the line it pushes down; on the last line of a page; in a paragraph with `w:keepNext`; object longer than the rest of the page.
- In a cell narrower than the object; in a header, footnote, text box, two columns (an object in column 1 reaching into 2), a continuous section.
- A very long word, a field, a footnote reference, an inline picture, an equation or a tab beside an object.
- Justified text with one word on a side; centred lines split in two; numbered paragraph whose label has no room.

## Questions for step 2
1. For each kind, side and mode: what box or outline blocks text, with which distances, rounded how?
2. What part of a line (space before, leading, letters, descent) must touch the object to count?
3. What is the narrowest usable gap left, right and between objects, for pictures, shapes, VML, frames and tables?
4. How does Word pick the side for `largest` and when `left` or `right` has no room?
5. How is an outline cut by a line, and when do tight and through differ?
6. When does Word use the saved outline, and when its own? What about a missing one or a turned object?
7. Where exactly do the parts of a line begin and end, and how is each aligned, justified and tabbed? In right-to-left text, which part comes first? Do underline, highlight and borders cross the gap?
8. How do several objects work together, and in which order are they placed?
9. What is the first line below an object, and does space before or after count there?
10. How do lists, hanging indents, borders, shading, line numbers and drop caps behave beside an object?
11. When an object overlaps a table, a nested one or a floating one: does the table move aside or below, does text in its cells wrap, or do they overlap, in each mode?
12. What happens if wrapping moves the anchor to another line, column or page?
13. Does a header or footer object, or one in another column, a footnote or a text box push body text? Does a body object push footnotes and their separator?
14. Where does the next line start after each `w:clear`, beside objects left, right and centred, with each kind of wrapping, floating tables and frames?
15. Which distances win when anchor and wrap element disagree, and what are they when absent?
16. Does `wp:effectExtent` inside the wrap element count?
17. Do widow and keep rules look at lines before or after wrapping?
18. Do VML and DrawingML objects of the same size give the same lines?
19. Which text boxes let text come close with `w:textboxTightWrap`, and what do `mso-wrap-mode` and `o:cliptowrap` do?
