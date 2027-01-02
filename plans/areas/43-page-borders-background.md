# 43. Page borders and page background
Lines or pictures around the page and the colour or picture behind it. Table borders are [32](32-table-borders.md), paragraph borders 22, watermarks 57.

## Settings
Shared type: `w:CT_Border/`.
- **Page borders**, `w:pgBorders` in a section (2%):
  - **On which pages**, `w:display`: `allPages`, `firstPage`, `notFirstPage`. Absent: all. First page means of the section.
  - **Measured from**, `w:offsetFrom`: `page`, `text`. Absent: text.
  - **In front or behind**, `w:zOrder`: `front`, `back`. Absent: front.
  - **Sides**: `w:top`, `w:left`, `w:bottom`, `w:right`, each with `w:val`, `w:sz`, `w:space`, `w:color`, `w:themeColor`, `w:themeTint`, `w:themeShade`, `w:shadow`, `w:frame`. Custom corner and picture references (`r:id`, `topLeft` and so on) are ignored by Word.
- **Line styles**: `single`, `thick`, `double`, `dotted`, `dashed`, `dotDash`, `dotDotDash`, `triple`, `thinThickSmallGap`, `thickThinSmallGap`, `thinThickThinSmallGap`, `thinThickMediumGap`, `thickThinMediumGap`, `thinThickThinMediumGap`, `thinThickLargeGap`, `thickThinLargeGap`, `thinThickThinLargeGap`, `wave`, `doubleWave`, `dashSmallGap`, `dashDotStroked`, `threeDEmboss`, `threeDEngrave`, `outset`, `inset` (25, as in [32](32-table-borders.md)), 2 to 96 eighths of a point. `nil`, `none`: no border.
- **Picture borders** ("Art"), 170 of them, `w:sz` in whole points, 1 to 31: `apples`, `archedScallops`, `babyPacifier`, `babyRattle`, `balloons3Colors`, `balloonsHotAir`, `basicBlackDashes`, `basicBlackDots`, `basicBlackSquares`, `basicThinLines`, `basicWhiteDashes`, `basicWhiteDots`, `basicWhiteSquares`, `basicWideInline`, `basicWideMidline`, `basicWideOutline`, `bats`, `birds`, `birdsFlight`, `cabins`, `cakeSlice`, `candyCorn`, `celticKnotwork`, `certificateBanner`, `chainLink`, `champagneBottle`, `checkedBarBlack`, `checkedBarColor`, `checkered`, `christmasTree`, `circlesLines`, `circlesRectangles`, `classicalWave`, `clocks`, `compass`, `confetti`, `confettiGrays`, `confettiOutline`, `confettiStreamers`, `confettiWhite`, `cornerTriangles`, `couponCutoutDashes`, `couponCutoutDots`, `crazyMaze`, `creaturesButterfly`, `creaturesFish`, `creaturesInsects`, `creaturesLadyBug`, `crossStitch`, `cup`, `decoArch`, `decoArchColor`, `decoBlocks`, `diamondsGray`, `doubleD`, `doubleDiamonds`, `earth1`, `earth2`, `eclipsingSquares1`, `eclipsingSquares2`, `eggsBlack`, `fans`, `film`, `firecrackers`, `flowersBlockPrint`, `flowersDaisies`, `flowersModern1`, `flowersModern2`, `flowersPansy`, `flowersRedRose`, `flowersRoses`, `flowersTeacup`, `flowersTiny`, `gems`, `gingerbreadMan`, `gradient`, `handmade1`, `handmade2`, `heartBalloon`, `heartGray`, `hearts`, `heebieJeebies`, `holly`, `houseFunky`, `hypnotic`, `iceCreamCones`, `lightBulb`, `lightning1`, `lightning2`, `mapPins`, `mapleLeaf`, `mapleMuffins`, `marquee`, `marqueeToothed`, `moons`, `mosaic`, `musicNotes`, `northwest`, `ovals`, `packages`, `palmsBlack`, `palmsColor`, `paperClips`, `papyrus`, `partyFavor`, `partyGlass`, `pencils`, `people`, `peopleWaving`, `peopleHats`, `poinsettias`, `postageStamp`, `pumpkin1`, `pushPinNote2`, `pushPinNote1`, `pyramids`, `pyramidsAbove`, `quadrants`, `rings`, `safari`, `sawtooth`, `sawtoothGray`, `scaredCat`, `seattle`, `shadowedSquares`, `sharksTeeth`, `shorebirdTracks`, `skyrocket`, `snowflakeFancy`, `snowflakes`, `sombrero`, `southwest`, `stars`, `starsTop`, `stars3d`, `starsBlack`, `starsShadowed`, `sun`, `swirligig`, `tornPaper`, `tornPaperBlack`, `trees`, `triangleParty`, `triangles`, `tribal1`, `tribal2`, `tribal3`, `tribal4`, `tribal5`, `tribal6`, `triangle1`, `triangle2`, `triangleCircle1`, `triangleCircle2`, `shapes1`, `shapes2`, `twistedLines1`, `twistedLines2`, `vine`, `waveline`, `weavingAngles`, `weavingBraid`, `weavingRibbon`, `weavingStrips`, `whiteFlowers`, `woodwork`, `xIllusions`, `zanyTriangles`, `zigZag`, `zigZagStitch`.
- **Space**, `w:space`: 0 to 31 points from the edge or the text.
- **Whole document**: `w:bordersDoNotSurroundHeader`, `w:bordersDoNotSurroundFooter` (only with "text"), `w:alignBordersAndEdges` (pulls paragraph and table borders within 10.5 pt onto the page border). Absent: off.
- **First page different**, `w:titlePg`: to check whether it matters for `w:display`.
- **Page background**, `w:background` (3%): `w:color` (`auto` or RGB), `w:themeColor`, `w:themeTint`, `w:themeShade`, or a drawing inside (gradient, texture, pattern, picture): `v:background` `fill` `fillcolor` `o:bwmode` `o:bwpure` `o:bwnormal` ([72](72-colours.md)) `o:targetscreensize`, or `w:drawing`.
- **Show the background**, `w:displayBackgroundShape`: on, off. Absent: off.
- Dialog: Borders and Shading > Page Border: None, Box, Shadow, 3-D, Custom; Apply to whole document, this section, first page only, all except first page; width ¼ to 6 pt for lines, 1 to 31 pt for art; Options: margins, Measure from, Align paragraph borders and table edges with page border, Always display in front, Surround header, Surround footer.

## Not in the file
- Pictures of the art borders: they are part of Word. Their tiling, stretching, corners, and how colour applies.
- Word prints the background only if the option "print background colours and images" is on (off in a new installation; [74](74-print-and-view-options.md)).
- Exact place of thick and compound lines against the distance; rounding; corners.
- Automatic text colour on a dark background.

## Where it can be set
Borders per section; background for the whole document.

## Works together with
- [39](39-paper-margins.md) margins, gutter, mirror, page arrangement. [40](40-sections-breaks.md) several sections on a page. [41](41-headers-footers.md) tall headers. [42](42-columns.md). [47](47-notes.md) notes inside the border. [32](32-table-borders.md), 22 joining with other borders. 49 objects in front of or behind it. 54 fills, 57 old shapes for the background. 25 theme colours. 11 automatic colour.
- 3: `printColBlack`.
- 50 objects that wrap at a page border. Also 33, 44, 46, 51, 52, 72, 74, as their entries say.

## Extremes
- Each line style and art name at the smallest and largest size; size and space beyond the range; only one, two or three sides; a different style on each side; art on one side, line on the other.
- Space 0 from the page (outside the printable area) and 31; "text" with margins 0; border wider than the margin.
- Small paper, landscape, turned text, two pages on a sheet.
- Background with no colour, `auto`, white, a picture missing from the file; several sections, first page only and one page.
- Shadow and frame with each style.

## Questions for step 2
1. To which part of the line (outer, middle, inner) does the space count, for page and for text, per style?
2. With "text", what does the border surround: margins, real header and footer, notes?
3. How are art borders tiled, coloured and cornered at each size?
4. What does each line style look like here, and is it the same drawing as in tables?
5. Which section's border prints on a shared page, and which page is "first"?
6. When exactly does `w:alignBordersAndEdges` move or hide borders?
7. `w:shadow`: on which sides, how thick, how far, which colour? `w:frame`: which sides are turned over in uneven and 3-D lines?
8. Is the background in the reference PDF, does it cover the whole page, and how are gradients, textures, patterns and pictures of `w:background` drawn?
9. Is `w:displayBackgroundShape` needed for printing?
10. Does `back` put the border behind shading and pictures?
11. Do headers that push the body move a "text" border?
12. Does automatic text turn white on a dark page background?
