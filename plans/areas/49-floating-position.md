# 49. Position and layers of floating objects
Where an anchored picture, shape, text box, group or chart stands, what it covers, and which page it goes to. Text around it is [50](50-text-wrapping.md). Floating tables are area 37, frames area 24.

Documents: 36% have a floating object; 24% in front of text, 11% behind it. Offsets from: column 17.5%, page 5.3%, margin 4.7% across; paragraph 21%, page 4%, margin 1.5% down. Aligned 4.8%.

## Settings
**DrawingML** (`wp:anchor`)
- Across, `wp:positionH` `relativeFrom`: margin, page, column, character, leftMargin, rightMargin, insideMargin, outsideMargin.
- Down, `wp:positionV` `relativeFrom`: margin, page, paragraph, line, topMargin, bottomMargin, insideMargin, outsideMargin.
- Each holds one of: offset `wp:posOffset` (EMU, signed 32 bit); alignment `wp:align` (across left, right, center, inside, outside; down top, bottom, center, inside, outside); percentage `wp14:pctPosHOffset`, `wp14:pctPosVOffset` (thousandths of a percent, may be negative). Word writes a percentage in an `mc:Choice` with an offset as fallback.
- Simple position: `simplePos` (true, false) with `wp:simplePos` `x` `y` from the page corner. Word writes 0.
- Size, `wp:extent` `cx` `cy`; `wp:effectExtent` `l` `t` `r` `b`; the object's own `a:xfrm`.
- Size relative to the page, `wp14:sizeRelH` `relativeFrom` (margin, page, leftMargin, rightMargin, insideMargin, outsideMargin) with `wp14:pctWidth`; `wp14:sizeRelV` `relativeFrom` (margin, page, topMargin, bottomMargin, insideMargin, outsideMargin) with `wp14:pctHeight`. 0 means not relative. MS-ODRAWXML: Word 2010 takes only positive values.
- Order: `relativeHeight` (0 to 4294967295), `behindDoc` (true, false).
- `layoutInCell` (true, false), `allowOverlap` (true, false), `hidden` (true, false); `wp:docPr` `id`, `hidden`. All but `hidden` are required in the schema.
- "Lock anchor", `locked` (VML `w10:anchorlock`): said to matter only while dragging.
- Keep proportions: `noChangeAspect` on the locks (`a:picLocks`, `a:spLocks`, `a:grpSpLocks`, `a:cxnSpLocks`, `a:graphicFrameLocks`, `a14:cpLocks`), `preferRelativeResize`, VML `o:lock` `aspectratio`.
- "Move object with text" is not a setting of its own: it switches between paragraph and page references.
- `w:drawing`, `a:graphic`, `a:graphicData` `uri`, as in 48.

**VML** (`style` of `v:shape`, `v:group`, `v:rect` …)
- `position` (static, absolute; relative is not supported); `left`, `top`, `margin-left`, `margin-top` (Office adds them up); `margin-right`, `margin-bottom`, `right`, `bottom` unsupported; `width`, `height`; `flip`, `rotation`; `visibility` (hidden, inherit, visible).
- `mso-position-horizontal`: absolute, left, center, right, inside, outside. `mso-position-vertical`: absolute, top, center, bottom, inside, outside.
- `mso-position-horizontal-relative`: margin, page, text, char, left-margin-area, right-margin-area, inner-margin-area, outer-margin-area. `mso-position-vertical-relative`: margin, page, text, line, top-margin-area, bottom-margin-area, inner-margin-area, outer-margin-area.
- `mso-left-percent`, `mso-top-percent`: tenths of a percent, −10000 to 10000. `mso-width-percent`, `mso-height-percent`: 10 to 10000, with `mso-width-relative` (margin, page, left-margin-area, right-margin-area, inner-margin-area, outer-margin-area; absent = page) and `mso-height-relative` (margin, page, top-margin-area, bottom-margin-area, inner-margin-area, outer-margin-area).
- `z-index`: a negative number is behind the text. Office keeps order and sign, not the number.
- `w10:wrap` `anchorx`, `anchory`: margin, page, text. `o:allowincell` (absent = true in Office), `o:allowoverlap` (absent = true).
- `o:gfxdata`: a packed DrawingML copy of the shape, which may win over the VML.

## Not in the file
- Rounding: offset, alignment, percentage, size and turned box, each to EMU, twips, pixels or dots, in which order.
- The anchor's paragraph, line and letter: an anchor in the middle of a run, at a line end, in an empty or hidden paragraph, before a page break.
- Which page the object goes to when its paragraph splits, and whether the paragraph moves with the object.
- Objects pushed back onto the page (old modes) or left hanging over the edge.
- Moving apart objects that mustn't overlap; order of anchors in the same paragraph.
- Order of drawing: header and footer, behind text, text, in front; equal `relativeHeight`; objects of the body against those of cells, text boxes, notes.
- Header and footer objects look paler on screen, not on paper.
- Objects wholly off the page are left out of the PDF.

## Where it can be set
Directly on the object; VML shape type (`v:shapetype`); document defaults for VML (`w:shapeDefaults`, `w:hdrShapeDefaults`). Word's Layout dialog: Position (Alignment Left, Centered, Right; Book layout Inside, Outside of Margin or Page; Absolute position; Relative position in percent of the page or a margin, not of a column, character, paragraph or line; Move object with text, Lock anchor, Allow overlap, Layout in table cell), Size (Absolute, Relative, Rotation, Scale, Lock aspect ratio, Relative to original picture size). Groups place their parts (56).

## Works together with
- Wrapping (50): an object that wraps moves its own anchor line, and in old modes its place is rounded differently.
- Page size, margins, gutter, mirrored margins (39), sections (40), columns (42), page parity for inside and outside, first and even headers (41).
- Paragraph indents, spacing before, numbering, direction: what "column", "paragraph", "line" and "character" mean.
- Tables (28 to 38): a cell as the reference, rows growing, rows across pages, nested tables, floating tables (37).
- Page-break rules (23), tracked changes (61: deleted or moved anchors), footnotes (47).
- Turned objects (51, 53): the box before or after turning. Outlines and effects (53, 54): in VML and `.doc` they count when aligned (earlier note).
- Layout options (3): `w:shapeLayoutLikeWW8`, `w:printBodyTextBeforeHeader`, `w:layoutTableRowsApart`. Compatibility modes (2): most rules differ before 15.
- 22 paragraph shading over objects behind the text; 11 highlight over objects behind the text. 21 is the anchor's top before or after the space. Also 14, 24, 43, 44, 46, 52, 55, 56, 57, 58, 64, 67, 68, 69, 70, 74, as their entries say.

## Extremes
- Every reference with every way of placing, in every mode: also pairs that make no sense (align to `character`, percentage of `line`).
- Offsets 0, negative, half twips, beyond the page on each side, ±2147483647; percentages 0, above 100, below 0, with hundredths.
- A margin of 0; negative margins; the header taller than the top margin; a landscape section; a last page with one line.
- Anchor in a header, footer, footnote, endnote, comment, text box, group, frame, nested cell, merged cell, repeated header row, hidden text, content control, field, deleted text, the last paragraph mark of a cell or document.
- Object taller or wider than the page, than the cell, than the column; size 0.
- Two, three and many objects that mustn't overlap, side by side, without room for both.
- Same `relativeHeight`, 0, the highest; behind text in the header against in front in the body; behind a shaded cell or paragraph, behind page colour.
- Both `wp:align` and `wp:posOffset`; neither; `simplePos` true with other values; `wp14:` percentages without fallback; the same object in VML and DrawingML at different places.

## Questions for step 2
1. For every reference and mode: where does it begin, how long is it, and how do column, indent, gutter, direction and mirrored margins change it? Whose margins and columns count when two sections share the page?
2. How are offsets, alignments and percentages rounded, across and down, in DrawingML, VML and `.doc`?
3. Which box is placed: `wp:extent`, with `wp:effectExtent`, or the turned or outlined one?
4. What are `character` and `line` when the anchor is first, last, after a picture, in a hidden or empty paragraph, or in right-to-left text?
5. How do inside and outside work on odd and even pages, with and without mirrored margins, down the page too?
6. How are relative sizes worked out and rounded, do they keep proportions, and do turned objects swap them?
7. Does `simplePos` ever count?
8. In a cell, what does each reference mean with `layoutInCell` on and off, per mode, and in right-to-left tables, and does the row grow?
9. How does Word separate objects with `allowOverlap` off: who moves, where to, by how much, when there's no room, against objects of another kind or floating tables? Also one in the body against one in the header, or one in front of the text against one behind it?
10. Which objects does Word push back onto the page, and in which modes?
11. Which page gets an object whose anchor line moves because of the object itself?
12. In which order are all objects, text, shading, borders, headers and page borders painted, and how are ties settled?
13. What does `hidden` on `wp:anchor`, `wp:docPr` and VML `visibility` do to drawing, wrapping and room?
14. When DrawingML, its VML fallback and `o:gfxdata` disagree, which one is used?
15. Where do objects anchored in headers, footers, notes, comments and text boxes stand for each reference? Does Word drop or move any of them?
16. What does `w:printBodyTextBeforeHeader` change?
17. Which objects beyond the page are left out of the PDF, and which are cut?
18. What place does an object get when its paragraph lies in a split row, a repeated header row, or a continued footnote?
19. Do the proportion locks count when Word works out a relative size, or a size that disagrees with the shape's own?
20. Does a locked anchor change the object's page or place?
21. Where does an object go whose anchor stands after a page, column or line break in its paragraph?
