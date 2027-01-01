# 53. Shapes, lines and arrows
The outline of every shape: ready-made and free forms, straight and bent lines, line style, dashes, ends and arrowheads. What fills it and every effect is [54](54-fills-effects.md), its text [55](55-text-boxes.md), groups [56](56-groups-canvases.md), VML [57](57-vml-wordart-watermarks.md).

## Settings
**Frame:** `wps:wsp` > `wps:spPr` > `a:xfrm` with `a:off` `x` `y`, `a:ext` `cx` `cy` (0 to 27273042316900 EMU in the standard, less in Word), `rot` (60000ths of a degree), `flipH`, `flipV`. `a:off` of a shape outside a group should be 0. Other kinds: `a:sp`, `pic:pic` (51), connectors `wps:cNvCnPr`, `a:cNvCxnSpPr`.

**Kind of shape**
- `a:prstGeom` `prst`: line, lineInv, triangle, rtTriangle, rect, diamond, parallelogram, trapezoid, nonIsoscelesTrapezoid, pentagon, hexagon, heptagon, octagon, decagon, dodecagon, star4, star5, star6, star7, star8, star10, star12, star16, star24, star32, roundRect, round1Rect, round2SameRect, round2DiagRect, snipRoundRect, snip1Rect, snip2SameRect, snip2DiagRect, plaque, ellipse, teardrop, homePlate, chevron, pieWedge, pie, blockArc, donut, noSmoking, rightArrow, leftArrow, upArrow, downArrow, stripedRightArrow, notchedRightArrow, bentUpArrow, leftRightArrow, upDownArrow, leftUpArrow, leftRightUpArrow, quadArrow, leftArrowCallout, rightArrowCallout, upArrowCallout, downArrowCallout, leftRightArrowCallout, upDownArrowCallout, quadArrowCallout, bentArrow, uturnArrow, circularArrow, leftCircularArrow, leftRightCircularArrow, curvedRightArrow, curvedLeftArrow, curvedUpArrow, curvedDownArrow, swooshArrow, cube, can, lightningBolt, heart, sun, moon, smileyFace, irregularSeal1, irregularSeal2, foldedCorner, bevel, frame, halfFrame, corner, diagStripe, chord, arc, leftBracket, rightBracket, leftBrace, rightBrace, bracketPair, bracePair, straightConnector1, bentConnector2, bentConnector3, bentConnector4, bentConnector5, curvedConnector2, curvedConnector3, curvedConnector4, curvedConnector5, callout1, callout2, callout3, accentCallout1, accentCallout2, accentCallout3, borderCallout1, borderCallout2, borderCallout3, accentBorderCallout1, accentBorderCallout2, accentBorderCallout3, wedgeRectCallout, wedgeRoundRectCallout, wedgeEllipseCallout, cloudCallout, cloud, ribbon, ribbon2, ellipseRibbon, ellipseRibbon2, leftRightRibbon, verticalScroll, horizontalScroll, wave, doubleWave, plus, flowChartProcess, flowChartDecision, flowChartInputOutput, flowChartPredefinedProcess, flowChartInternalStorage, flowChartDocument, flowChartMultidocument, flowChartTerminator, flowChartPreparation, flowChartManualInput, flowChartManualOperation, flowChartConnector, flowChartPunchedCard, flowChartPunchedTape, flowChartSummingJunction, flowChartOr, flowChartCollate, flowChartSort, flowChartExtract, flowChartMerge, flowChartOfflineStorage, flowChartOnlineStorage, flowChartMagneticTape, flowChartMagneticDisk, flowChartMagneticDrum, flowChartDisplay, flowChartDelay, flowChartAlternateProcess, flowChartOffpageConnector, actionButtonBlank, actionButtonHome, actionButtonHelp, actionButtonInformation, actionButtonForwardNext, actionButtonBackPrevious, actionButtonEnd, actionButtonBeginning, actionButtonReturn, actionButtonDocument, actionButtonSound, actionButtonMovie, gear6, gear9, funnel, mathPlus, mathMinus, mathMultiply, mathDivide, mathEqual, mathNotEqual, cornerTabs, squareTabs, plaqueTabs, chartX, chartStar, chartPlus.
- Its handles, `a:avLst` > `a:gd` `name` `fmla` (`adj`, `adj1` to `adj8`): absent = the shape's own default; too large, negative, unknown names.
- Free form, `a:custGeom`: `a:avLst`, `a:gdLst`, `a:ahLst` (`a:ahXY` `gdRefX` `minX` `maxX` `gdRefY` `minY` `maxY`, `a:ahPolar` `gdRefR` `minR` `maxR` `gdRefAng` `minAng` `maxAng`, with `a:pos`: meant for editing, but does Word hold a saved value to these limits?), `a:cxnLst` > `a:cxn` `ang` (where connectors dock), `a:rect` `l` `t` `r` `b` (room for text, 55), `a:pathLst`.
- Each `a:path`: `w`, `h` (own coordinates; absent = 0, meaning the shape's size), `fill` (none, norm, lighten, lightenLess, darken, darkenLess), `stroke` (true, false), `extrusionOk` (3-D, 54). Steps: `a:moveTo`, `a:lnTo`, `a:cubicBezTo`, `a:quadBezTo`, `a:arcTo` `wR` `hR` `stAng` `swAng`, `a:close`; points `a:pt` `x` `y`.
- Formulas in `fmla`: `val`, `*/`, `+-`, `+/`, `?:`, `abs`, `at2`, `cat2`, `cos`, `max`, `min`, `mod`, `pin`, `sat2`, `sin`, `sqrt`, `tan`. Built-in names: l, t, r, b, w, h, hc, vc, ls, ss, wd2 to wd32, hd2 to hd10, ssd2 to ssd32, cd2, cd4, cd8, 3cd4, 3cd8, 5cd8, 7cd8.
- Neither or both of `a:prstGeom` and `a:custGeom`.
- Connected ends, `a:stCxn` and `a:endCxn` `id` `idx`: does Word reroute the line on opening?

**Line**, `a:ln`
- Width `w`: 0 to 20116800 EMU (1584 pt); absent = from the style. Without that, or at 0, Microsoft says one dot of the device; our PDFs have nothing under 0.14 pt.
- `cap`: rnd, sq, flat. `cmpd`: sng, dbl, thickThin, thinThick, tri. `algn`: ctr, in.
- Paint: `a:noFill`, `a:solidFill`, `a:gradFill`, `a:pattFill` (details in 54).
- Dashes `a:prstDash` `val`: solid, dot, dash, lgDash, dashDot, lgDashDot, lgDashDotDot, sysDash, sysDot, sysDashDot, sysDashDotDot; or `a:custDash` of `a:ds` `d` `sp` (percent of the width).
- Joins: `a:round`, `a:bevel`, `a:miter` `lim`; absent = from the theme, else round. Even with `a:round`, Office draws 31 kinds with mitred corners (MS-OI29500, and measured): cube, moon, chevron, the elliptical ribbons, plus, most arrows, stars and maths signs.
- Ends `a:headEnd`, `a:tailEnd`: `type` none, triangle, stealth, diamond, oval, arrow; `w`, `len` sm, med, lg (absent = med).
- Hand-drawn look, `ask:lineSketchStyleProps` `sd` > `ask:type` > `ask:lineSketchNone`, `ask:lineSketchCurved`, `ask:lineSketchFreehand`, `ask:lineSketchScribble`, `ask:seed`: the file may hold the result as `a:custGeom`.
- Table and effect lines of drawings in 56.

**Style:** `wps:style` or `a:style` with `a:lnRef` `idx` (0 none, 1 to 3 of the theme's `a:lnStyleLst`), colour for `phClr`; `a:fontRef` `idx` (major, minor, none) in 55. Word's gallery of shape styles uses these.

**Others:** `bwMode` (clr, auto, gray, ltGray, invGray, grayWhite, blackGray, blackWhite, black, white, hidden); `id`, `hidden` of `wps:cNvPr` or `a:cNvPr`; `wps:cNvSpPr`, `a:cNvSpPr` `txBox`; `o:gfxdata` in VML may hold this DrawingML; theme defaults `a:objectDefaults` with `a:spDef`, `a:lnDef`, `a:txDef`, which may only count when drawing something new.

## Not in the file
- The definitions of the ready-made shapes: `presetShapeDefinitions.xml` of the standard, which Word may not follow everywhere.
- Arithmetic of the formulas (integer or not, order of rounding), zero divisors, angles of arcs in stretched shapes, arcs to curves (how many pieces).
- Rounding of points to EMU, twips or dots, and digits in the PDF. Thin lines: smallest width, hairline for 0.
- Exact lengths of every dash, with each cap; where a dash pattern starts, and whether it's fitted to corners or to the length.
- Arrowheads: shape, size against line width, smallest size, how much the line is shortened, at curves and very short lines.
- Two- and three-part lines: the share of each part; joins and ends of them; drawn as a path or as filled outline.
- Mitre limits, joins at closed paths, zero-length pieces, line `in` against `ctr`.
- Which path of several gets the shadow, arrowheads and gradient.
- Lightness of `lighten`, `darken` and the like.
- Order: fill, line, text. Text under or over the line.

## Where it can be set
Directly; shape style; theme; the shape type in VML; chart elements (67), SmartArt (68), pictures (51), ink fallbacks (69). Word's Format Shape pane, Line: none, solid, gradient; colour, transparency, width, compound type, dash type, cap type, join type, begin and end arrow type and size, sketched style.

## Works together with
- Size and place (48, 49): a line lies half outside the frame. Wrapping (50): outline of the shape or its frame?
- Fills, shadows, 3-D (54); text area (55); odd scaling in groups (56), where the line width may or may not grow.
- Theme (25): line styles, colours, `phClr`. Turned and mirrored shapes: arrowheads, gradients.
- PDF: clip, transparency, compatibility modes (2): do 15 and 14 draw the same?
- Also 51, 57, 67, 68, 70, as their entries say.

## Extremes
- Size 0 in one direction (straight lines) and in both; 1 EMU; 22 in; very flat shapes whose handles exceed the half.
- Width 0, 1, 3175, 1584 pt; wider than the shape; dashed lines shorter than a dash; double line of 0.25 pt.
- Every shape with lowest, highest and absurd handles; turned by 45°, 90°; mirrored both ways; upright text.
- Paths without `a:moveTo`, without `a:close`, empty, one point, crossing itself (which filling rule?), with `w` or `h` 0, thousands of points.
- Arrowheads on closed shapes, on several paths, on lines shorter than the head, at sharp angles, on dashed and double lines, on the ends of curves.
- Connectors turned by 90° and mirrored as Word writes them; connected to shapes that are missing.
- Callout tails and free forms far outside the frame: wrapping, `wp:effectExtent`, edges of cell, page and canvas.
- Unknown `prst`; `a:ln` without children; `w` without paint; style and direct setting both.
- DrawingML against its VML fallback; shapes inline, in a cell, in a header.

## Questions for step 2
1. Does each ready-made shape follow the standard's definition, for default and extreme handles and several sizes? Which don't?
2. How are formulas computed and points rounded, and how are arcs written as curves?
3. Where is the frame after rounding, for lines, flat and turned shapes?
4. Which width is drawn for every line width, and what about 0 and very thin ones?
5. What are the exact dash and gap lengths for each preset and cap, where do they start, and how does `a:custDash` round?
6. What is the exact outline and position of every arrowhead at each of its nine sizes and for thin lines? How is the line shortened?
7. How are `dbl`, `thickThin`, `thinThick`, `tri` split, joined and ended?
8. Which joins, mitre limits and caps are used when nothing says so?
9. Where are the outer and inner edges of a line with `algn="in"` and with `ctr`, at 1, 6 and 20 pt, on closed and open paths, and do text room or `wp:effectExtent` change?
10. What do `fill` and `stroke` of a path do, which brightness steps exactly?
11. Which values win: direct, style, theme? What if the theme lacks the line style?
12. What is drawn without `a:ln`, without a style, or with an unknown shape?
13. Does Word draw sketched lines from the seed or from the saved outline?
14. Does Word reroute connectors when opening, inside and outside a canvas?
15. Is a free form filled by the even-odd or the winding rule?
16. Do `a:spDef`, `a:lnDef` and `a:txDef` change shapes already in the file?
17. Which scaling applies to line widths, dashes and heads in a scaled group?
18. → [51](51-crop-rotate-recolour.md), question 11.
