# 55. Text boxes
Word text inside shapes: its room, insets, direction, vertical place, fitting, linked boxes and what's cut. The shape is [53](53-shapes-lines-arrows.md), its place [49](49-floating-position.md), WordArt bending [57](57-vml-wordart-watermarks.md). Text of charts and SmartArt is in [67](67-charts.md) and [68](68-smartart.md).

## Settings
**DrawingML**, `wps:wsp`
- Text: `wps:txbx` `id` > `w:txbxContent` (paragraphs, tables, controls). `wps:linkedTxbx` `id` `seq`: continuation of the box with that id, in order.
- `normalEastAsianFlow` (true, false): East Asian letters upright or turned in turned text. `wps:cNvSpPr` or `a:cNvSpPr` `txBox` (true, false): made as a text box.
- `wps:bodyPr` (and `a:bodyPr`):
  - Insets `lIns`, `rIns` (absent = 91440 EMU), `tIns`, `bIns` (absent = 45720); may be negative in the schema.
  - Vertical place `anchor`: t, ctr, b; the schema also has `just` and `dist`. `anchorCtr` (true, false): centred across as one block.
  - Direction `vert`: horz, vert, vert270, wordArtVert, eaVert, mongolianVert, wordArtVertRtl. Word's dialog offers horizontal, turned 90°, turned 270°, and with East Asian text stacked kinds.
  - `wrap`: none, square. `vertOverflow`: overflow, ellipsis, clip. `horzOverflow`: overflow, clip.
  - Turning `rot` of text against the shape; `upright` ("Do not rotate text").
  - Columns `numCol` (1 to 16), `spcCol`, `rtlCol`: does Word use them?
  - `spcFirstLastPara`, `compatLnSpc`, `forceAA`, `fromWordArt`.
  - Fitting: `a:noAutofit`; `a:spAutoFit` (shape grows to fit); `a:normAutofit` `fontScale` (1 to 100%) `lnSpcReduction` (0 to 13200%), a PowerPoint feature; none of them.
  - `a:prstTxWarp` (57), `a:scene3d`, `a:sp3d`, `a:flatTx` (54).
- Room for text in the shape: `a:rect` `l` `t` `r` `b` of the shape definition (53).
- Style: `a:fontRef` `idx` and its colour: does it change Word text? Theme `a:objectDefaults` with `a:spDef`, `a:lnDef`, `a:txDef`.

**VML**, in `w:pict` (and in `w:drawing` fallbacks)
- `v:textbox` `id`, `inset` (left, top, right, bottom; absent 0.1, 0.05, 0.1, 0.05 in; any may be empty), `style`: `layout-flow` (horizontal, vertical, vertical-ideographic, horizontal-ideographic), `mso-layout-flow-alt` (bottom-to-top, top-to-bottom), `mso-fit-shape-to-text`, `mso-fit-text-to-shape`, `mso-next-textbox`, `mso-direction-alt`, `mso-rotate` (0, 90, 180, 270), `mso-text-scale`, `direction` (ltr, rtl, context).
- On the shape: `v-text-anchor` (top, middle, bottom, top-center, middle-center, bottom-center, top-baseline, bottom-baseline and their centred kinds), `mso-wrap-style`, `o:insetmode` (57), `textboxrect` in `v:path`.

**In the document:** `w:doNotVertAlignInTxbx`, `w:shapeLayoutLikeWW8` and other layout options (3); paragraph setting `w:textboxTightWrap` (50).

## Not in the file
- Real room: text rectangle minus insets minus half the line? Rounded how? Smallest room.
- Height of a growing box: saved size or worked out again when opening; which line spacing counts; grows down, or from the middle.
- Hidden text below the edge: whole lines or cut at the edge; with and without line; where exactly the clip runs.
- Vertical centring: height of the text with space before, after, last paragraph mark, tables, floating parts.
- Turned text: order of insets, which side is the top, letters in the PDF.
- Breaking a story over linked boxes.
- Word's default text box style (Normal, with no space after) is saved directly.

## Where it can be set
Directly in the shape; VML shape type; document defaults for VML (`w:shapeDefaults`). Word's pane: Layout & Properties > Text Box (vertical alignment, text direction, do not rotate text, resize shape to fit text, margins, wrap text in shape); Create Link.

## Works together with
- All text, paragraph and table areas: same rules inside? Line spacing (20), grid (45), footnotes (not allowed inside), columns, page-break rules (no breaking).
- Wrapping inside a box around other objects (50); objects anchored in a box (49, not allowed for most).
- Size by percentage (49) with growing height. Inline boxes (48): line height follows the grown box.
- Turned, mirrored shapes (53), groups with scaling (56): letters keep their size. Transparent fill, shadow on text, 3-D (54).
- Fields, numbering and page numbers inside: counted in which order with body text? Style lists (26, 27).
- Tracked changes (61), vertical text (63), right-to-left (64), compatibility modes (2).
- 21 space at a box's top and bottom. 16 division in boxes. 17 alignment in a box that doesn't wrap. 19 tabs in a box that doesn't wrap. 28 100% width in a box. 35 tables across linked boxes. 41 boxes in headers, do they push the body. 57 the old form of a box. 59 headings and captions in boxes. Also 15, 18, 39, 66, 68, 70, as their entries say.

## Extremes
- No text at all, one empty paragraph, only a table, a picture wider than the box, a word wider than the box.
- Insets 0, negative, larger than the box; box 0 or 1 pt high; text much longer than the box with each `vertOverflow`.
- Each shape with unusual text room: ellipse, triangle, callout, arrow, star, free form with `a:rect` empty or inverted.
- Every direction with every vertical place, fitting, and inset; shape turned 45°, 90°, 180°, mirrored upside down.
- `wrap="none"` with long lines, several paragraphs, alignment right and centre, tabs.
- Linked: chain of 3, across pages, missing part, circle, first box too small for a line, a text after the last box.
- Box in a box, in a cell, header, footnote, group, canvas, frame.
- Box taller than the page; grows over the page end.
- DrawingML and VML with different text; box only in VML; modes 15, 14, 12, 11.

## Questions for step 2
1. What rectangle holds the text, for each shape, line width, inset and mode, and how is it rounded?
2. Where do first line and last line stand, for each `anchor`, with spacing, tables and empty paragraphs?
3. Does Word resize an `a:spAutoFit` box on opening, in which direction, and when does it keep the saved size? What about the objects and text around it?
4. What does Word do with `a:normAutofit` and its two numbers?
5. What is printed of text that's too long: which lines, cut where, for each `vertOverflow`, `horzOverflow`, kind of box and mode?
6. How wide is a box with `wrap="none"`, and to which side does it grow?
7. What do `anchorCtr`, `numCol`, `spcCol`, `rtlCol` and `rot` do in Word?
8. How is text drawn for each `vert`, with Latin and East Asian letters, `normalEastAsianFlow`, and each inset?
9. What does `upright` do at every angle?
10. How does text turn and mirror with its shape? When is it upside down?
11. How does a story run through linked boxes: widow rule, order `seq`, missing parts, tables with repeated header rows, boxes of other widths and directions?
12. Do these hold in a box as in the body: line and character grid, automatic hyphenation, tabs, line numbers, `w:keepLines`, `w:keepNext`, `w:widowControl`?
13. Does the style's font colour reach Word text?
14. Which numbering order do lists, fields, notes references and headings in boxes follow? Do `TOC` and `STYLEREF` find styled text in DrawingML and VML boxes?
15. Do VML boxes give the same lines as DrawingML ones, also when converted by Word?
16. Is text inside a shape without `txBox` treated differently from a text box?
17. In which order are fill, line, text and nested objects drawn?
18. What do `spcFirstLastPara`, `compatLnSpc`, `forceAA` and `a:flatTx` do in Word?
19. What do `mso-rotate`, `mso-text-scale`, `mso-fit-text-to-shape` and `direction` do in old boxes?
20. What do a page break, a column break and `w:pageBreakBefore` do in a single box and in a linked one?
