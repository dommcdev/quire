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

