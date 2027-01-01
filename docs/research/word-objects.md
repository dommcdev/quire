# How Word places pictures and shapes

## State and next steps

Check anchor precision, wrapping, shapes and text boxes. Measurements, model and synthetic files: `quire-corpus/sweep/phase3-objects/`. Use the [reference environment](../reference-environment.md) and [text model](word-text.md).

## Blind checks

Predictions saved before Word printed the documents. Compare each number with a tolerance of 0.006 pt.

| Seed | Test | Exact cases |
| --- | --- | ---: |
| 7300 + mode | Inline, six numbers per case, random EMU dimensions, indent, optional A and B, four independent Arial sizes | 400/400 (100 each in 15, 14, 12, 11) |
| 7420 + mode | Floating pictures, matrix or absence, random reference pairs, alignment, offsets, percentages and front/back | 300/300 (120 in 15, 60 each in 14, 12, 11) |
| 7420 + mode | First line beside or below an object, both intervals, all wrap styles and sides | 291/300; all nine explained below |

## Inline pictures

**Confirmed for whole twips, mode 15.** The image matrix bypasses the printer grid. Use points directly, with no page scale. In `i1`, 16 widths starting at 720 twips print as 36, 36.05, 36.1 pt and so on. After Arial 11 A at 72 pt the image starts at 79.337 pt (72 + 1366 × 11 / 2048); the A itself starts at 72.024. The image bottom is the exact baseline; the text baseline still uses printer dots.

**Confirmed, single spacing.** Let A and D be the largest ascent including gap and the largest descent among actual letters, both zero without text. Let F be the full single-line height of the picture run's font. Use `max(A, picture height, F − D)` above and `D` below. Ignore the mark. In modes 14, 12 and 11 use F = 0 beside text, or the mark's full height alone. This predicts all 16 successive image bottoms in `i2` within 0.006 pt, varying all four sizes independently (Arial 8–30 pt, pictures 6 and 24 pt).

**Confirmed, equal extents in `wp:extent` and `a:xfrm`.** Take width and height in EMU. Floor each separately to whole twips (635 EMU), giving W and H. Use H for the ascent above. Place the top left at the exact line x plus exact text advance, and baseline minus H. Fit the original aspect ratio into W by H at that top left: multiply both original dimensions by `min(W / width, H / height)` in like units. For the next letter, finish the preceding text's dot correction, then add `floor(W / 2.4)` dots, W in twips. Apply the ordinary baseline and PDF text rules. `frac` (25 transitions), `mix` (120 random) and `mode14`, `mode12`, `mode11` (48 each) match all four matrix numbers, the text baseline and the following B or mark x in all 289 cases.

## Pixels in the PDF

- **Confirmed, inward crops.** Word embeds the cropped pixels and keeps the same destination matrix. With source width N and crop fractions L and R (values divided by 100000), the new width is `round(N × (1 − L − R))`, likewise vertically. All 50 random cuts of a 192 × 128 PNG in `crop` agree. A negative left crop of −10% in `i3` reuses the full source, scales the width to 72/1.1 pt and shifts right by the difference. Mixed signs and sampling at fractional edges are unknown.
- **Confirmed observations.** In `pixel*`, all 18 noisy RGB PNG, RGBA PNG and JPEG sources (96 to 1200 pixels wide) became 8-bit DeviceRGB JPEG, even the small JPEG was recompressed. The luminance quantization table starts 8, 6, 5, 8, 12, 20, 26, 31 (standard quality 75). Alpha goes into a separate gray soft mask, byte-exact at 96 × 48. Solid, striped and four-colour patterns used Flate with interpolation off; the colour gradient used JPEG.
- **Likely, per axis.** At 1 × ½ inch the raster stayed at source size through 270 × 135, became 199 × 137 at 275 × 137, and 199 × 99 from 280 × 140 up. A 950 × 475 source used at 23 sizes through 3 × 1½ inches shared one 599 × 299 image across pages (`down`). A repeated source can therefore print at far above 200 dpi. Exact threshold, downsampling kernel, grouping of repeated images, compression choice and clip rectangle rounding are unknown.

## Floating pictures

**Confirmed for mode 15**, one column, ordinary left-to-right body paragraphs. In `refs` and `ref2` all 216 cases agree, including clipping. Each axis has a reference start O and length L:

| Reference | O | L for alignment |
| --- | --- | --- |
| page | page edge | page dimension |
| margin | text area edge | text area dimension |
| column | column start, before indent | column width |
| left, right, top or bottom margin | start of that strip | margin thickness |
| inside or outside margin | as above; inside is left/top on odd pages, right/bottom on even pages | margin thickness |
| character | start of the preceding character | 0 |
| paragraph | paragraph top before space before | object height (all alignments coincide here) |
| line | line top | line height |

For an offset, add whole twips to O (positive fractional offsets truncate). For alignment, add 0, half or all of `L − object size` without rounding half twips away. Inside and outside follow page parity; vertical inside/outside relative to page sits 18 pt in from the edge. For `wp14:pctPos*Offset`, add the fraction of **L**, using text area dimensions for character, paragraph and line. **Likely:** discard hundredths and thousandths of one percent first: 33333 and 12345 give 33.3% and 12.3%. A partially off-page picture keeps its matrix and is clipped; one completely outside may have no PDF operation. One twip showing suffices in `ref2`.

**Character and line, confirmed in `multi15` and `multi14`.** After “Second” on line two at x = 84 pt the character reference is 84 + the exact advance of “Secon” = 115.19 pt. The first series had only A before the anchor, putting this at line start. With 6.65 pt before and 20 pt lines the paragraph starts at 102 pt and the second line at 128.65 pt.

**Earlier modes, likely.** `ref14`, `ref12`, `ref11` agree on all 84 cases each. Line alignment uses zero length, vertical outsideMargin behaves like insideMargin. Page left/right aligns against the inner edge of the margin strip, limited to the page. Column left respects the indent. Other margins remain untested.

## Wrapping

Tests use a single anchored picture, 468 pt of text, repeated Arial 12 X and space, exact 16 pt line height. Measured first printed line: start, baseline and word count on **each** side. `wr`, `wr14` (198 each), `wr2` and its three earlier modes (119 each) agree on all 872 cases with the provisional model below.

**Order matters.** Round position, size and distance separately to 1/4096 pt, then add. For example, 5586 + 1896 + 36 twips places text 3133 dots from the column edge; treating it as 7518 twips gives 3132. This fixes four half-dot errors in seed 7420. The remaining five are tight wrap before mode 15: ignore `distT` and `distB` there. `dist15` and `dist14` confirm with 60-twip distances and offsets on either side of contact (108/108 cases).

- **Square, confirmed.** Expand by `distL/T/R/B`. Require positive overlap with the column and line: 319 twips down affects the first line, 320 doesn't. Keep the column intervals outside the rectangle. Discard widths under 360 twips (18 pt), symmetrically. For bothSides fill left then right on the same baseline. Fit words at exact widths excluding the trailing space. The right start is column start plus the expanded right edge in dots relative to the column. `largest` compares remaining widths; ties go left in 15, right earlier. For `left` with no room, mode 14 can use the right instead.
- **Top and bottom, confirmed.** With positive overlap, skip to the expanded bottom and start the whole line there. A one-twip overlap counts; touching the column edge doesn't. Retain fractional dots for the baseline rule.
- **Tight, likely.** Exclude the polygon's horizontal projection through the line band. For two opposing 108 pt right triangles, the right limit follows the sloping edge at the line bottom when it widens downwards, at the top when it narrows. A rectangular polygon touching the line top from above still counts. If no side fits, advance whole lines. In 15 the left minimum is 360 twips but on the right 360 fails and 361 works; half-dot right edges round up. This behaves like a tiny positive adjustment on the right; its size is unknown. In 14 both sides take 180 twips. Other slopes, concave polygons and variable line heights need more checks.

## Questions

1. Pictures (46% of documents): how do inline width and height become dots, affect mixed text and line height, and map source pixels and crops to the PDF?
2. Floating objects (36%): which rectangle or text position is the origin for offsets, alignment and percentages? What can cross a page edge?
3. How much of a line remains beside square and tight wraps or under top and bottom wrap? Which gaps, side choice and minimum lane width apply?
4. Where is text printed inside a fixed or automatically sized box? How do insets and vertical alignment interact?
5. Where are a shape's path and outline, and how thick is the stroke?
6. How are groups and rotations transformed, and where does front or back enter drawing order?
7. Which rules also hold for VML?

## Groups and text boxes (1 January 2027)

Synthetic documents printed in Word (`probe-*` in the lab folder), mode 15:

- **A picture in a group is cropped as one on its own is.** `probe-group-pic-crop`:
  a 400x200 picture with `srcRect` l/r 25% prints 200x200 pixels in the same box;
  t 50% prints 400x100. Its outline and effects are likewise its own. Built: the
  grouped-picture reader dropped all three.
- **Group scaling does not scale insets or outline width.** `probe-scale2` and
  `probe-scale-half`: a text box in a group scaled 2x and 1/2x keeps its 3.6 pt
  top inset and 1 pt outline in both. The empty picture behind its text starts
  half the outline plus the top inset below the box top in both.
- **A grouped picture's box is exact, not snapped to dots.** `probe-group-pic`:
  ten pictures at EMU offsets print at the exact EMU-to-point places (78.74 pt
  wide and so on), sharing the dominant pixel size of the largest use.
- **`a:spAutoFit` refits the box to its text, and an in-line drawing to its
  boxes.** `probe-group-autofit`: a 15 pt tall box with three lines grows to
  58.9 pt; a 150 pt box with one line shrinks to 24.95 pt; a `noAutofit`
  neighbour stays 15 pt. `probe-autofit-inline`: a lone in-line 15 pt box with
  three lines takes 58.9 pt of its line. `probe-autofit-after`: an in-line
  group stored 200 pt tall whose fitted boxes reach 58.9 and 24.95 pt takes
  58.9 pt, so the following paragraph comes at once. Built for boxes in a
  group and for in-line drawings; a floating group's extent and wrapping after
  refitting are not yet checked.
- **The empty picture's pixel count is still not a rule.** `probe-empty-sizes`:
  widths 720/1000/1440/1619/1620/1621/2000/2880 twips print
  99/138/200/224/225/225/277/400 pixels; heights 360/395/396/397/720 print
  49/55/55/55/100. `probe-empty-pos`: 1620x396 twips prints 225x55 at all 21
  places tried. `probe-empty-w2`: widths 600/660/700/710/719/720/721/730/760/
  800/1440/2880 twips print 83/91/97/98/99/99/99/101/105/110/199/399 pixels,
  and the same 360-twip height prints 49 or 50 pixels depending on the row.
  `probe-empty-w720pos`: 720 twips prints 100 pixels at eleven of twelve left
  offsets and 99 at one. `probe-empty-h2`: heights 300/340/359/360/361/380/
  420/720 twips print 41/47/49/49/49/52/58/99 pixels. The same nominal box
  prints different counts in different documents, so the count comes out of
  Word's own arithmetic on the way to the page, not from the box size alone.
  Neither `floor(twips/7.2)` nor `(5*twips-1)/36` fits all sides.
