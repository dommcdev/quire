# 12. Text borders and shading
A box around words, and colour behind them. The same on paragraphs: [22](22-paragraph-borders.md). Highlight: [11](11-lines-and-colour.md).

## Settings
Shared type: `w:CT_Border/`.
- **Border** `w:bdr` (1% of documents), one setting for all four sides:
  - `w:val`: `nil`, `none`, `single`, `thick`, `double`, `dotted`, `dashed`, `dotDash`, `dotDotDash`, `triple`, `thinThickSmallGap`, `thickThinSmallGap`, `thinThickThinSmallGap`, `thinThickMediumGap`, `thickThinMediumGap`, `thinThickThinMediumGap`, `thinThickLargeGap`, `thickThinLargeGap`, `thinThickThinLargeGap`, `wave`, `doubleWave`, `dashSmallGap`, `dashDotStroked`, `threeDEmboss`, `threeDEngrave`, `outset`, `inset` (the last two are drawn as single, by Microsoft's notes)
  - `w:sz` eighths of a point 2 to 96 (picture borders: whole points 1 to 31), `w:space` points 0 to 31, both 0 if absent
  - `w:color` RGB or `auto`, `w:themeColor`, `w:themeTint`, `w:themeShade`, `w:shadow`, `w:frame`
  - Picture borders, meant for pages, are legal here too:
    `apples`, `archedScallops`, `babyPacifier`, `babyRattle`, `balloons3Colors`, `balloonsHotAir`, `basicBlackDashes`, `basicBlackDots`, `basicBlackSquares`, `basicThinLines`, `basicWhiteDashes`, `basicWhiteDots`, `basicWhiteSquares`, `basicWideInline`, `basicWideMidline`, `basicWideOutline`, `bats`, `birds`, `birdsFlight`, `cabins`, `cakeSlice`, `candyCorn`, `celticKnotwork`, `certificateBanner`, `chainLink`, `champagneBottle`, `checkedBarBlack`, `checkedBarColor`, `checkered`, `christmasTree`, `circlesLines`, `circlesRectangles`, `classicalWave`, `clocks`, `compass`, `confetti`, `confettiGrays`, `confettiOutline`, `confettiStreamers`, `confettiWhite`, `cornerTriangles`, `couponCutoutDashes`, `couponCutoutDots`, `crazyMaze`, `creaturesButterfly`, `creaturesFish`, `creaturesInsects`, `creaturesLadyBug`, `crossStitch`, `cup`, `decoArch`, `decoArchColor`, `decoBlocks`, `diamondsGray`, `doubleD`, `doubleDiamonds`, `earth1`, `earth2`, `eclipsingSquares1`, `eclipsingSquares2`, `eggsBlack`, `fans`, `film`, `firecrackers`, `flowersBlockPrint`, `flowersDaisies`, `flowersModern1`, `flowersModern2`, `flowersPansy`, `flowersRedRose`, `flowersRoses`, `flowersTeacup`, `flowersTiny`, `gems`, `gingerbreadMan`, `gradient`, `handmade1`, `handmade2`, `heartBalloon`, `heartGray`, `hearts`, `heebieJeebies`, `holly`, `houseFunky`, `hypnotic`, `iceCreamCones`, `lightBulb`, `lightning1`, `lightning2`, `mapPins`, `mapleLeaf`, `mapleMuffins`, `marquee`, `marqueeToothed`, `moons`, `mosaic`, `musicNotes`, `northwest`, `ovals`, `packages`, `palmsBlack`, `palmsColor`, `paperClips`, `papyrus`, `partyFavor`, `partyGlass`, `pencils`, `people`, `peopleWaving`, `peopleHats`, `poinsettias`, `postageStamp`, `pumpkin1`, `pushPinNote2`, `pushPinNote1`, `pyramids`, `pyramidsAbove`, `quadrants`, `rings`, `safari`, `sawtooth`, `sawtoothGray`, `scaredCat`, `seattle`, `shadowedSquares`, `sharksTeeth`, `shorebirdTracks`, `skyrocket`, `snowflakeFancy`, `snowflakes`, `sombrero`, `southwest`, `stars`, `starsTop`, `stars3d`, `starsBlack`, `starsShadowed`, `sun`, `swirligig`, `tornPaper`, `tornPaperBlack`, `trees`, `triangleParty`, `triangles`, `tribal1`, `tribal2`, `tribal3`, `tribal4`, `tribal5`, `tribal6`, `triangle1`, `triangle2`, `triangleCircle1`, `triangleCircle2`, `shapes1`, `shapes2`, `twistedLines1`, `twistedLines2`, `vine`, `waveline`, `weavingAngles`, `weavingBraid`, `weavingRibbon`, `weavingStrips`, `whiteFlowers`, `woodwork`, `xIllusions`, `zanyTriangles`, `zigZag`, `zigZagStitch`, `earth3`
- **Shading** `w:shd` (10%): `w:val` pattern, `w:color` of the pattern, `w:fill` behind it, `w:themeColor`, `w:themeTint`, `w:themeShade`, `w:themeFill`, `w:themeFillTint`, `w:themeFillShade`. Patterns: `nil`, `clear`, `solid`, `horzStripe`, `vertStripe`, `reverseDiagStripe`, `diagStripe`, `horzCross`, `diagCross`, `thinHorzStripe`, `thinVertStripe`, `thinReverseDiagStripe`, `thinDiagStripe`, `thinHorzCross`, `thinDiagCross`, `pct5`, `pct10`, `pct12`, `pct15`, `pct20`, `pct25`, `pct30`, `pct35`, `pct37`, `pct40`, `pct45`, `pct50`, `pct55`, `pct60`, `pct62`, `pct65`, `pct70`, `pct75`, `pct80`, `pct85`, `pct87`, `pct90`, `pct95`. Microsoft: `nil` is ignored on text. Colours: RGB, `auto`.

## Not in the file
- Which neighbours share one box or one fill: same border, other fonts, sizes, colours, fields, links.
- Height of the box and fill: of the line, of the run or of its font; room that the box takes left and right, and above and below.
- Ends at a line break: whether each part gets side lines. Spaces at line ends.

## Where it can be set
Direct, character and paragraph style, defaults, table style, numbering level, paragraph mark.

## Works together with
Line height (20), line breaks (15), paragraph borders and shading (22), cell shading (33), automatic text colour (11), raised text (8), letter spacing (10), tabs (19), right-to-left (64), vertical text (63), cuts in the PDF: spaces in bordered text stand alone (6).

17 boxed spaces in stretched lines. Also 13, 23, 48, 72, as their entries say.

## Extremes
Widest line and largest distance on one letter; a box over three lines and over a page end; two boxes side by side; 0, 1, 97 and 255 as size, 32 as distance; box on spaces, a tab, a picture, a whole paragraph; lines of exact height lower than the box; every side near the margin, and in a narrow cell.

## Questions for step 2
1. How much width do border and distance add, at the start, the end and a line break?
2. Do they make the line taller, and by which height is the box drawn?
3. Which neighbouring runs share a box? A fill? Also across a paragraph's end?
4. How are double, triple, thick-thin, wave, 3-D and picture borders drawn on text?
5. What do `w:shadow` and `w:frame` do? Notes say `none` with `w:frame` still changes how spaces are cut.
6. How are the 38 patterns drawn, and is it the same as on paragraphs?
7. Which lies on top: highlight, run shading, paragraph shading, cell shading?
8. Is a paragraph mark's, tab's or trailing space's border or fill visible?
