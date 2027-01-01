# Embedded previews (EMF, WMF) as Word writes them

Word plays a metafile into a PDF form: text as text, lines as lines. The form's size, grid and
rounding are at the top of `crates/quire-pdf/src/metafile.rs`, fitted to the forms of 38 EMFs in
28 documents; 12 documents whose EMFs are covered whole are exact. A file with anything not
covered stays a picture.

## Rectangles and pens (issue #6, first part)

Measured against Word's stored PDFs of `wDateValueFormat` (three EMFs, 70 rectangles and 159
lines between them) and `tdf122563` (2 rectangles).

- **`EMR_RECTANGLE`** is the box as written, with no half-pixel shift: the path is
  `grid.area(left, top, right, bottom)`, filled with the brush and outlined with the pen in one
  path (`re B*`, `re S` with a null brush, `re f*` with a null pen). Example: the bar
  `(80, 214, 87, 366)` is `54.238 23.109 4.7374 103.17 re`, and the whole-chart rectangle
  `(0, 0, 599, 399)` is `0 0.7139 406.06 270.84 re` — the right and bottom edges are where the
  record says, not a pixel beyond.
- **A cosmetic pen** (width 0 or 1, or an alternate pen) is one pixel wide. Its line goes from
  the middle of its first pixel to the middle of its last, which is the one before its end, with
  square (projecting) caps. This was already built for level and upright lines going right or
  down; it now also covers lines going left or up (the last pixel is then the one after the end)
  and a line of one pixel, which is a point. A cosmetic line at an angle is not measured.
- **A wide pen from `EMR_CREATEPEN`** (width 2 in the evidence) is geometric: as many pixels
  wide as it says, from point to point as written — no half-pixel shift at either end — with butt
  caps. The diagonal `(66, 88)` to `(83, 78)` is `44.739 211.82 m 56.269 218.62 l` at 1.3535 pt,
  twice the 0.67677 pt pixel. Level and upright wide lines follow the same rule.
- **A geometric pen from `EMR_EXTCREATEPEN`** (style `0x10200`, width 2) instead follows the
  cosmetic endpoint rule at its full width, with square caps: `(54, 23)` to `(68, 23)` is
  `36.957 255.59 m 45.755 255.59 l` at 1.3535 pt. Only solid pens with no style entries and no
  bitmap are covered; a null brush in the pen is a null pen.
- **An alternate pen** (`PS_ALTERNATE`, style `0x208`) is a hairline of 0.14 pt in the pen's
  colour, with the cosmetic endpoints and square caps (11 grid lines in `wDateValueFormat`, whose
  pixel is 0.67677 pt). No dashed pen (`PS_DASH` and kin) occurs in any EMF in the corpus, so
  those still stay pictures.

Not checked: cosmetic lines at an angle, wide pens wider than 2, geometric pens with round or
bevel joins, inside-frame pens on rectangles, and whether the 0.14 pt hairline is a constant or
scales with the pixel (only one pixel size is in the evidence). In `wDateValueFormat` Word also
outlines the first bar at the previous line's width (1.3535 pt instead of 0.67677 pt); that
statefulness is not reproduced. Those documents still stay pictures for other records
(`EMR_POLYGON` in `tdf122563`, text and clips in `wDateValueFormat` are covered but the first-bar
width and other faults remain), so this rule is checked against Word's numbers, not by documents
turning exact.

## Polygons

- **`EMR_POLYGON`** is its points as written, with no half-pixel shift, filled with the brush and
  outlined with the pen in one closed path. The 13 grid lines of `tdf122563` are polygons with a
  null pen; the top one, logical points from (-13, 13) through (11258, -13) in a window of 2540
  units to 96 pixels, is `-0.37062 65.789 m -0.37062 66.152 l -0.37062 66.515 l 326.69 66.515 l
  … h f*` in Word's form. A stroked polygon is not in the evidence; the pen is drawn as for a
  rectangle. `tdf122563` still stays a picture: its text carries the opaque option, which is not
  yet measured.

## WMF: the box and the grid, measured so far (issue #6, third part)

Not built. This is what Word's stored PDFs of the six named documents show, written down before
building, as the issue asks. `cc41c632d154` has no WMF in it (its previews are EMF), so the
evidence is five documents: three of equations (`038d2bfec4fc`, `5085b43d990e`,
`tdf138465min`) and two of form controls (`b456d9ec71b8`, `activex_checkbox`).

- **The form is a form**, as with EMF: a `Meta` XObject whose matrix maps its box to 72 pt
  square, placed on the page by a matrix in inches of the picture's box in the document
  (174 × 35.25 pt of style is `2.4167 … 0.49028 cm`). Text inside is text (`Tf`/`Tm`/`TJ`), lines
  are strokes, and a bitmap inside is an image.
- **The box is a little larger than the placeable header's size.** An equation of 5568 × 1120
  units at 2304 to the inch (174 × 35 pt) gets a box of 174.92 × 36.057 pt; the checkbox of
  163 × 68 at 96 to the inch (122.25 × 51 pt) gets 122.89 × 51.706 pt; the controls of 71 × 24
  at 96 (53.25 × 18 pt) get 54.053 × 18.78 pt. The excess is 0.6–1.1 pt each way and is not yet
  a formula: it is not one logical unit (0.03125 pt in the equations, 0.75 pt in the controls),
  and not a constant either.
- **Places scale by the placeable inch, then some.** In the checkbox, text at logical x = 18 is
  at 13.563 pt in the form, which is 18 × 122.89/163: the form's width over the placeable width,
  not 72/96. Its font of height 15 is 11.39 pt, which is 15 × 51.706/68, the same with the
  heights. In an equation, a line from logical (64, 552) to (615, 552) of a 5568 × 1120 window
  is `2.01 18.125 m 19.35 18.125 l` in a form 174.92 × 36.057 pt: across, 64 and 615 scale by
  about 174.92/5568 with a small offset; down, 552 from the top lands 17.93 pt from the top,
  a little more than 552 × 36.057/1120 = 17.77 pt. So there is an offset or a different window
  than the placeable box, not yet pinned down.
- **Pens and fonts don't scale plainly.** The equations' pen is 0.50856 pt wide in form after
  form, whatever the picture's size on the page; a font of height 470 logical units is 15.257 pt
  with its text squeezed to 0.73759 across, where 470 units at 2304 to the inch is 14.69 pt.
  Which records set these (the window and viewport extents, the map mode, the font's width) is
  the next thing to measure, with prints made for the purpose rather than fitted to these.

Until the box and the offset are rules, WMF previews stay pictures: a drawing that's only partly
right is worse than a picture.

## Counting what keeps previews from being drawn (issue #23)

Counted every EMF and WMF in the test documents (87 documents, 578 files, thumbnails excluded;
30 EMFs already covered whole). A file's blockers are the instructions or settings the player
doesn't cover; "sole" means that blocker alone keeps the file a picture.

| Blocker | Sole | In any file |
| --- | ---: | ---: |
| WMF (not drawn at all) | 494 | 494 |
| `EMR_STRETCHDIBITS` | 7 | 9 |
| EMF+ `DrawImage` (401B) | 4 | 6 |
| `EMR_STRETCHBLT` | 4 | 4 |
| Text with the opaque option | 3 | 4 |
| Turned text (escapement 900) | 3 | 4 |
| A raster operation that isn't copy | 1 | 1 |
| EMF+ `DrawPath` (4015) | 1 | 11 |
| Paths (`BEGINPATH`…`FILLPATH`/`STROKEPATH`/`SELECTCLIPPATH`) | 0 | 17 |
| `POLYLINETO16` / `POLYBEZIERTO16` / `POLYPOLYGON16` | 0 | 13 / 7 / 1 |
| EMF+ `DrawLines` (4014) | 0 | 7 |
| Cosmetic diagonal lines | 0 | 4 |

So after WMF, the worth-building list is bitmaps, opaque text and turned text; paths and the
16-bit polygon records never occur alone. Dashed pens occur in no file, as before.

## Opaque text, bitmaps and turned text (issue #23)

- **Text with the opaque option** (`ETO_OPAQUE`) fills its rectangle with the background
  colour, under the text. Every such record in the corpus (20 in `tdf122563`, 4 in `mathtype`)
  has an empty rectangle and a transparent background mode, so nothing is filled and the text
  is drawn as usual; Word's form for `tdf122563` has the text as text and no fill behind it.
  A non-empty rectangle is filled in the background colour (`EMR_SETBKCOLOR`, white by
  default); that case is not in the corpus and is not measured against Word. Text in an opaque
  background *mode* still stays a picture.
- **`EMR_STRETCHDIBITS`** copying a whole uncompressed 24- or 32-bit bitmap (`SRCCOPY`,
  RGB colours) is drawn as an image in the form at its destination rectangle, rows from the
  bottom for a positive height. Word puts the bitmap in the form at its own size: 312 by 703
  in `tdf109137`, whose destination is the whole frame. Cropped, paletted, compressed or
  other-raster-operation bitmaps stay pictures; the alpha byte of a 32-bit bitmap is not
  checked.
- **Turned text** a quarter turn counter-clockwise (escapement 900) goes up the form: the
  baseline starts at the reference point, centred text half its width below it, moved right by
  the ascent, with Word's text matrix `0 1 -1 0`. The y-axis label in `wDateValueFormat`
  (Arial, advances summing to 94, centred on (0, 206)) starts at `8.1454 99.822` in Word's
  form. Other angles, and turned text that isn't centred, are not measured; other angles stay
  pictures.
