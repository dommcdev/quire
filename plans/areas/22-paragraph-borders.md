# 22. Paragraph borders and shading
Lines around paragraphs, between them and beside them, and colour behind them. Around words: [12](12-text-borders.md). Cells: 32, 33. Pages: 43.

## Settings
**Borders** `w:pBdr` (14% of documents), one element per side: `w:top`, `w:left`, `w:bottom`, `w:right`, `w:between` (between joined paragraphs, rare), `w:bar` (a line beside the paragraph, rare). Most are bottom only, then all four, then top and bottom. Each has:
- `w:val`: `single` (by far most), `nil`, `none`, `thinThickSmallGap`, `thickThinSmallGap`, `double`, `dotted`, `dashed` (all seen in documents); `thick`, `dotDash`, `dotDotDash`, `triple`, `thinThickThinSmallGap`, `thinThickMediumGap`, `thickThinMediumGap`, `thinThickThinMediumGap`, `thinThickLargeGap`, `thickThinLargeGap`, `thinThickThinLargeGap`, `wave`, `doubleWave`, `dashSmallGap`, `dashDotStroked`, `threeDEmboss`, `threeDEngrave`, `outset`, `inset` (not seen). Microsoft: the last two are drawn as `single` here.
  Picture borders, meant for pages, are legal too: `apples`, `archedScallops`, `babyPacifier`, `babyRattle`, `balloons3Colors`, `balloonsHotAir`, `basicBlackDashes`, `basicBlackDots`, `basicBlackSquares`, `basicThinLines`, `basicWhiteDashes`, `basicWhiteDots`, `basicWhiteSquares`, `basicWideInline`, `basicWideMidline`, `basicWideOutline`, `bats`, `birds`, `birdsFlight`, `cabins`, `cakeSlice`, `candyCorn`, `celticKnotwork`, `certificateBanner`, `chainLink`, `champagneBottle`, `checkedBarBlack`, `checkedBarColor`, `checkered`, `christmasTree`, `circlesLines`, `circlesRectangles`, `classicalWave`, `clocks`, `compass`, `confetti`, `confettiGrays`, `confettiOutline`, `confettiStreamers`, `confettiWhite`, `cornerTriangles`, `couponCutoutDashes`, `couponCutoutDots`, `crazyMaze`, `creaturesButterfly`, `creaturesFish`, `creaturesInsects`, `creaturesLadyBug`, `crossStitch`, `cup`, `decoArch`, `decoArchColor`, `decoBlocks`, `diamondsGray`, `doubleD`, `doubleDiamonds`, `earth1`, `earth2`, `eclipsingSquares1`, `eclipsingSquares2`, `eggsBlack`, `fans`, `film`, `firecrackers`, `flowersBlockPrint`, `flowersDaisies`, `flowersModern1`, `flowersModern2`, `flowersPansy`, `flowersRedRose`, `flowersRoses`, `flowersTeacup`, `flowersTiny`, `gems`, `gingerbreadMan`, `gradient`, `handmade1`, `handmade2`, `heartBalloon`, `heartGray`, `hearts`, `heebieJeebies`, `holly`, `houseFunky`, `hypnotic`, `iceCreamCones`, `lightBulb`, `lightning1`, `lightning2`, `mapPins`, `mapleLeaf`, `mapleMuffins`, `marquee`, `marqueeToothed`, `moons`, `mosaic`, `musicNotes`, `northwest`, `ovals`, `packages`, `palmsBlack`, `palmsColor`, `paperClips`, `papyrus`, `partyFavor`, `partyGlass`, `pencils`, `people`, `peopleWaving`, `peopleHats`, `poinsettias`, `postageStamp`, `pumpkin1`, `pushPinNote2`, `pushPinNote1`, `pyramids`, `pyramidsAbove`, `quadrants`, `rings`, `safari`, `sawtooth`, `sawtoothGray`, `scaredCat`, `seattle`, `shadowedSquares`, `sharksTeeth`, `shorebirdTracks`, `skyrocket`, `snowflakeFancy`, `snowflakes`, `sombrero`, `southwest`, `stars`, `starsTop`, `stars3d`, `starsBlack`, `starsShadowed`, `sun`, `swirligig`, `tornPaper`, `tornPaperBlack`, `trees`, `triangleParty`, `triangles`, `tribal1`, `tribal2`, `tribal3`, `tribal4`, `tribal5`, `tribal6`, `triangle1`, `triangle2`, `triangleCircle1`, `triangleCircle2`, `shapes1`, `shapes2`, `twistedLines1`, `twistedLines2`, `vine`, `waveline`, `weavingAngles`, `weavingBraid`, `weavingRibbon`, `weavingStrips`, `whiteFlowers`, `woodwork`, `xIllusions`, `zanyTriangles`, `zigZag`, `zigZagStitch`, and `earth3`, which our list of items lacks. `custom` makes the file unreadable, by Microsoft's notes.
- `w:sz`: eighths of a point, 2 to 96, or whole points, 1 to 31, for picture borders; 0 if absent. Mostly 4, 6, 8, 12, 24.
- `w:space`: points, 0 to 31; 0 if absent. Mostly 1, 4, 10, 0.
- `w:color`: RGB or `auto`; `w:themeColor`, `w:themeTint`, `w:themeShade`.
- `w:shadow`, `w:frame`: on or off.

**Shading** `w:shd` (13%):
- `w:val`: `nil`, `clear`, `solid`, `horzStripe`, `vertStripe`, `reverseDiagStripe`, `diagStripe`, `horzCross`, `diagCross`, `thinHorzStripe`, `thinVertStripe`, `thinReverseDiagStripe`, `thinDiagStripe`, `thinHorzCross`, `thinDiagCross`, `pct5`, `pct10`, `pct12`, `pct15`, `pct20`, `pct25`, `pct30`, `pct35`, `pct37`, `pct40`, `pct45`, `pct50`, `pct55`, `pct60`, `pct62`, `pct65`, `pct70`, `pct75`, `pct80`, `pct85`, `pct87`, `pct90`, `pct95`. Nearly all are `clear`, a few `pct20`, `solid`, `pct10`. Microsoft: `nil` is ignored on paragraphs.
- `w:fill` and `w:color`, RGB or `auto`; `w:themeFill`, `w:themeFillTint`, `w:themeFillShade`, `w:themeColor`, `w:themeTint`, `w:themeShade`.

**Old options:** `w:doNotSuppressParagraphBorders` (8 files; only together with `w:doNotSuppressIndentation`, by Microsoft's notes), `w:swapBordersFacingPages`.
**Divisions from web pages** have borders of their own: `w:divId`, `w:webSettings`, `w:divs`, `w:divsChild`, `w:div` with `w:id`, `w:divBdr`, `w:blockQuote`, `w:bodyDiv`, `w:marTop`, `w:marBottom`, `w:marLeft`, `w:marRight`.

## Not in the file
- **Joining:** neighbours with the same borders and indents share one box. What else must agree?
- Where lines stand: outside the text by their distance, so the box is wider than the paragraph; height added above and below; which space is inside.
- Shading without borders: how far it reaches to each side, and whether gaps between shaded paragraphs are filled.
- Corners and ends of each style; patterns drawn as lines, dots or mixed colour, in which raster; order of drawing.
- The Borders dialog's "Setting: Box, Shadow, 3-D, Custom" and "Measure from: Text" only write the above. Its "Horizontal line" is a picture.

## Where it can be set
Direct, paragraph style, defaults, table style with conditions. Each side is inherited by itself. Not in numbering levels, by Microsoft's notes.

## Works together with
Indents, first line and hanging (18), space before and after (21), line height (20), neighbours, lists (27), tabs (19), alignment (17), page ends and keeping together (23), columns (42), frames and drop caps (24), floating objects beside the box (50), cells (30), right-to-left (64), mirrored pages, grid (45), automatic colour of text (11).

Also 12, 26, 29, 32, 33, 35, 37, 38, 43, 46, 49, 57, 61, as their entries say.

## Extremes
Box taller than a page; widest line with largest distance; sizes 0, 1, 97, 255 and distances 32, 100; narrower than a word; past the paper's edge; left and right indent crossed; only `w:between`; `nil` with size and space; an empty `w:pBdr`; between equal boxes: page, column and section breaks, a table, a hidden paragraph, a content control; exact lines of 1 pt; in cell, rows of exact height, turned cell, box, frame, header, footer, note, comment, column, with line numbers; text of 2 and 72 pt.

## Questions for step 2
1. What exactly must be equal for two paragraphs to join: each side, size, colour, distance, indents, style, direction, list, shading, alignment, frame?
2. Where does each line of each style stand, for each size and distance, and how much height does it add?
3. How are corners, double and triple lines, waves, 3-D and dashes drawn and where do patterns start?
4. Which space before and after lies inside borders and shading, for first, middle and last paragraphs?
5. What's drawn at a page's, column's and cell's end, in the middle of a paragraph and between joined ones?
6. What do `w:bar`, `w:shadow` and `w:frame` draw?
7. What do picture borders do on a paragraph?
8. How are the 38 patterns drawn, with every pair of colours and `auto`?
9. What does Word do with sizes, distances and colours that are out of range or missing: cut them to the limit, ignore the side, or take a default?
10. What happens beside floating objects, frames and with numbers in a hanging indent?
11. Which wins where paragraph, cell and run shading overlap?
12. Are divisions' borders and margins printed, for paragraphs, lists and rows, and in which order with the paragraph's own?
13. Do the two old options work, and in which mode?
14. Which colour does an automatic border line take on dark shading and on a dark page?
