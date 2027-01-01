# 67. Charts
Charts (`c:chartSpace`) and the newer kinds (`cx:chartSpace`), with their styles and the shapes drawn in them. Word draws from values saved in the file, not from the embedded workbook. Place and size: 48, 49. Colours, fills and effects as such: [54](54-fills-effects.md). Lines: [53](53-shapes-lines-arrows.md).

Documents: about 0.2% have a chart.

**Parts:** [A chart as a whole](#a-the-chart-as-a-whole) · [B data](#b-data) · [C axes](#c-axes) · [D series](#d-series-and-points) · [E labels](#e-labels-legend-title-table) · [F text](#f-text) · [G bar, column](#g-bar-and-column) · [H line, area, stock](#h-line-area-stock) · [I pie, doughnut](#i-pie-doughnut-pie-of-pie) · [J scatter, bubble](#j-scatter-and-bubble) · [K radar](#k-radar) · [L surface](#l-surface) · [M 3-D](#m-3-d) · [N newer kinds](#n-newer-kinds) · [O styles](#o-styles) · [P drawn shapes](#p-shapes-drawn-in-a-chart)

## Settings
True or false settings: absent element = often false, element without `val` = true.

### A. The chart as a whole
- Link: `c:chart` `r:id` or `cx:chart` `r:id` in `a:graphicData`; `c:chartSpace` > `c:chart` > `c:plotArea`.
- `c:style` 1 to 48 (absent 2), `c14:style` 101 to 148; style and colour parts (O). `c:roundedCorners` (absent: the schema says true, Office writes it), `c:date1904`, `c:lang`, `c:clrMapOvr` (`bg1`, `tx1`, `bg2`, `tx2`, `accent1` to `accent6`: accent1, accent2, accent3, accent4, accent5, accent6, `hlink`, `folHlink`).
- `c:spPr` on the chart, `c:plotArea`, walls, axes and each part (also `c14:spPr`, `c15:spPr`, `c16:spPr` in extensions) with `bwMode`: fill, line, effects.
- `c:plotVisOnly`, `c:dispBlanksAs` (span, gap, zero; absent = zero in the standard; a kind that can't do what's asked uses its own default: zero for 3-D areas and for stacked areas and lines, else gap), `c16r3:dispNaAsBlank` in `c16r3:dataDisplayOptions16`, `c:autoTitleDeleted`, `c:showDLblsOverMax`.
- Layout, `c:layout` (also `c15:layout`) > `c:manualLayout`: `c:layoutTarget` (inner, outer), `c:xMode`, `c:yMode`, `c:wMode`, `c:hMode` (edge, factor), `c:x`, `c:y`, `c:w`, `c:h`. `c:x` or `c:y` over 1, below 0 with `edge`, or below −1 with `factor`: Office ignores the whole `c:manualLayout`. `c:w` and `c:h` don't count for titles and labels.
- `c:printSettings` (`c:headerFooter` `alignWithMargins` `differentOddEven` `differentFirst` with `c:oddHeader` and the like, `c:pageMargins`, `c:pageSetup` `paperSize` `paperHeight` `paperWidth` `orientation` `blackAndWhite` `draft` …) is Excel's. `c:protection`, `c14:sketchOptions`, (`c14:inSketchMode`, `c14:showSketchBtn`), pivot buttons (`c14:pivotOptions` with `c14:dropZoneFilter`, `c14:dropZoneCategories`, `c14:dropZoneData`, `c14:dropZoneSeries`, `c14:dropZonesVisible`; `c16:pivotOptions16` with `c16:showExpandCollapseFieldButtons`) are shown only while editing in Excel: do pivot charts pasted into Word show field buttons?
- `c:pivotSource` > `c:name`, `c:fmtId` and `c:pivotFmts` > `c:pivotFmt`: formats for pivot charts; also `c15:pivotSource`.
- `c:externalData` `r:id` > `c:autoUpdate`; `c:userShapes` (P).
- `cx:chartSpace` and `c:chartSpace` may have `version`, `featureList`, `fallbackImg` (a picture for programs that can't draw it).

- Kinds Office offers: column, bar (clustered, stacked, 100%; flat and 3-D; 3-D column; as box, cylinder, cone, pyramid), line (plain, stacked, 100%, each with markers; 3-D), pie (flat, 3-D, exploded, pie of pie, bar of pie), doughnut (plain, exploded), area (plain, stacked, 100%; flat and 3-D), scatter (markers, straight or smooth lines with and without markers), bubble (flat, 3-D look), stock (HLC, OHLC, VHLC, VOHLC), surface (3-D, wireframe, contour, wireframe contour), radar (plain, markers, filled), combined (column and line, with second axis, area and column, custom), treemap, sunburst, histogram, Pareto, box and whisker, waterfall, funnel, map.

### B. Data
- `c:cat`, `c:xVal` from `c:strRef`, `c:numRef`, `c:multiLvlStrRef`, `c:strLit`, `c:numLit`; `c:val`, `c:yVal`, `c:bubbleSize` from `c:numRef`, `c:numLit`; `c:tx` of a series from `c:strRef` or `c:v`.
- `c:f` (formula, unused by Word?), caches `c:strCache`, `c:numCache`, `c:multiLvlStrCache` > `c:lvl`: `c:ptCount`, `c:formatCode`, `c:pt` `idx` `formatCode` > `c:v`. Missing points, `#N/A`, more points than `c:ptCount`. Absent categories = 1, 2, 3.
- `c16:literalDataChart`, `c16ac:multiLvlStrLit`, `c16:filteredLitCache`; filtered series (`c15:filteredBarSeries`, `c15:filteredLineSeries`, `c15:filteredPieSeries`, `c15:filteredAreaSeries`, `c15:filteredScatterSeries`, `c15:filteredBubbleSeries`, `c15:filteredRadarSeries`, `c15:filteredSurfaceSeries`) and categories (`c15:categoryFilterExceptions`, `c16:categoryFilterExceptions`, each `categoryFilterException`, `c15:filteredSeriesTitle`, `c15:filteredCategoryTitle`, `c15:fullRef`, `c15:levelRef`, `c15:formulaRef`, `c15:sqref`, `c15:autoCat`, `c15:cat`, `c15:ser`): left out of the drawing; their `c:idx` still counts for colours?
- Number formats, `c:numFmt` (`c15:numFmt`, `cx:numFmt`) `formatCode` `sourceLinked`: Excel's whole format language (sections, conditions, colours, fractions, exponents, dates, elapsed time, text, `General`, local currencies and digits).

### C. Axes
- Kinds: `c:catAx`, `c:valAx`, `c:dateAx`, `c:serAx`; `c:axId`, `c:crossAx`, `c:delete`, `c:axPos` (b, l, r, t; Office ignores it), secondary axes.
- `c:scaling`: `c:orientation` (maxMin, minMax), `c:min`, `c:max`, `c:logBase` (2 to 1000).
- `c:crosses` (autoZero, max, min) or `c:crossesAt`; `c:crossBetween` (between, midCat).
- `c:majorUnit`, `c:minorUnit` (above 0), `c:majorTimeUnit`, `c:minorTimeUnit`, `c:baseTimeUnit` (days, months, years), `c:auto`.
- `c:majorTickMark`, `c:minorTickMark` (cross, in, none, out; schema default cross), `c:tickLblPos` (high, low, nextTo, none), `c:tickLblSkip`, `c:tickMarkSkip`, `c:lblAlgn` (ctr, l, r), `c:lblOffset` (0 to 1000, absent 100), `c:noMultiLvlLbl`.
- `c:majorGridlines`, `c:minorGridlines`; `c:title`; `c:numFmt`; `c:txPr`.
- `c:dispUnits`: `c:builtInUnit` (hundreds, thousands, tenThousands, hundredThousands, millions, tenMillions, hundredMillions, billions, trillions) or `c:custUnit`, `c:dispUnitsLbl`.

### D. Series and points
- `c:ser`: `c:idx` (colour), `c:order`, `c:tx`, `c:spPr`, `c:invertIfNegative` (`c14:invertSolidFillFmt`), `c:varyColors`, `c16:uniqueId` and the like only name points.
- Points `c:dPt`: `c:idx`, `c:marker`, `c:bubble3D`, `c:explosion`, `c:spPr`, `c:pictureOptions`; kept in extensions by `c15:xForSave`, `c16:datapointuniqueidmap` (`c16:ptentry`, `c16:ptidx`, `c16:uniqueID`).
- Markers `c:marker`: `c:symbol` (auto, circle, dash, diamond, dot, none, picture, plus, square, star, triangle, x), `c:size` (2 to 72, absent 5), `c:spPr`.
- Picture fills `c:pictureOptions`: `c:applyToFront`, `c:applyToSides`, `c:applyToEnd`, `c:pictureFormat` (stretch, stack, stackScale), `c:pictureStackUnit`.
- Trendlines `c:trendline`: `c:name`, `c:trendlineType` (exp, linear, log, movingAvg, poly, power), `c:order` (2 to 6), `c:period` (2 and up), `c:forward`, `c:backward`, `c:intercept`, `c:dispRSqr`, `c:dispEq`, `c:trendlineLbl`.
- Error bars `c:errBars`: `c:errDir` (x, y), `c:errBarType` (both, minus, plus), `c:errValType` (cust, fixedVal, percentage, stdDev, stdErr), `c:noEndCap`, `c:plus`, `c:minus`, `c:val`.

### E. Labels, legend, title, table
- `c:dLbls` and single `c:dLbl` (`c:idx`, `c:delete`, `c15:dLbl`, `c16:dLbl`): `c:dLblPos` (bestFit, b, ctr, inBase, inEnd, l, outEnd, r, t; the default and the allowed ones depend on the kind of chart), `c:showLegendKey`, `c:showVal`, `c:showCatName`, `c:showSerName`, `c:showPercent`, `c:showBubbleSize`, `c:separator` (absent = by language), `c:numFmt`, `c:tx` > `c:rich`, `c:layout`, `c:showLeaderLines`, `c:leaderLines`.
- Newer: `c15:showLeaderLines`, `c15:leaderLines` (all kinds), `c15:showDataLabelsRange`, `c15:datalabelsRange` > `c15:f`, `c15:dlblRangeCache`; `c15:spPr` (label shapes, callouts); `c15:tx`; `c15:dlblFieldTable` > `c15:dlblFTEntry` `c15:txfldGUID` `c15:dlblFieldTableCache`; fields `a:fld` `type` in the text, with names such as VALUE, PERCENTAGE, CATEGORYNAME, SERIESNAME, XVALUE, YVALUE, BUBBLESIZE, CELLRANGE, CELLREF, TXLINK (Microsoft's documents don't list them).
- `c:legend`: `c:legendPos` (b, tr, l, r, t), `c:legendEntry` `c:idx` `c:delete`, `c:overlay`, `c:layout`, `c:txPr`.
- `c:title`: `c:tx` or the automatic text (name of a single series, else a local word), `c:overlay`, `c:layout`.
- `c:dTable`: `c:showHorzBorder`, `c:showVertBorder`, `c:showOutline`, `c:showKeys`.

### F. Text
`c:txPr`, `c:rich` (`cx:txPr`, `cx:rich`) hold DrawingML text, which isn't Word text. SmartArt ([68](68-smartart.md)), pasted shapes and tables (56) use the same.
- Body, `a:bodyPr`: `rot` (−90 to 90° for labels), `vert` (horz, vert, vert270, wordArtVert, eaVert, mongolianVert, wordArtVertRtl), `wrap` (none, square), `anchor` (t, ctr, b), `anchorCtr`, insets `lIns` `tIns` `rIns` `bIns`, `vertOverflow` (overflow, ellipsis, clip), `horzOverflow` (overflow, clip), `numCol`, `spcCol`, `rtlCol`, `upright`, `spcFirstLastPara`, `compatLnSpc`, `forceAA`, `fromWordArt`; `a:noAutofit`, `a:normAutofit` `fontScale` `lnSpcReduction`, `a:spAutoFit`.
- Levels, `a:lstStyle`: `a:defPPr`, `a:lvl1pPr`, `a:lvl2pPr`, `a:lvl3pPr`, `a:lvl4pPr`, `a:lvl5pPr`, `a:lvl6pPr`, `a:lvl7pPr`, `a:lvl8pPr`, `a:lvl9pPr`, chosen by `lvl` (0 to 8).
- Paragraph, `a:p` > `a:pPr`: `algn` (l, ctr, r, just, justLow, dist, thaiDist), `marL`, `marR`, `indent` (EMU), `defTabSz`, `rtl`, `eaLnBrk`, `latinLnBrk`, `hangingPunct`, `fontAlgn` (auto, t, ctr, base, b); `a:lnSpc`, `a:spcBef`, `a:spcAft` as `a:spcPct` (to 13200%) or `a:spcPts` (to 1584 pt); `a:tabLst` > `a:tab` `pos` `algn` (l, ctr, r, dec); bullets as in 68.
- Letters, `a:r` or `a:fld` or `a:br` or `a:endParaRPr`, `a:rPr` > or `a:defRPr`: `sz` (hundredths of a point, 100 to 400000), `b`, `i`, `u` (none, words, sng, dbl, heavy, dotted, dottedHeavy, dash, dashHeavy, dashLong, dashLongHeavy, dotDash, dotDashHeavy, dotDotDash, dotDotDashHeavy, wavy, wavyHeavy, wavyDbl), `strike` (noStrike, sngStrike, dblStrike), `cap` (none, small, all), `spc`, `kern`, `baseline` (percent), `normalizeH`, `kumimoji`, `lang`, `altLang`; `a:ln`, fill, effects, `a:highlight`, `a:uLn`, `a:uLnTx`, `a:uFill`, `a:uFillTx`; fonts `a:latin`, `a:ea`, `a:cs`, `a:sym`, `a:buFont` `typeface` (also `+mn-lt`, `+mj-lt` and the like) `panose` `pitchFamily` `charset`; `a:rtl`; `a:hlinkClick` with `ahyp:hlinkClr` `val` (hlink, tx).
- Charts take their default size (10 pt) and font from `c:txPr` of the chart, else the theme's minor font. Equations `a14:m` can't be made in charts in Word.
- A chart may bring its own theme, `a:themeOverride`, with `a:overrideClrMapping` or `a:clrMap` (dk1, lt1, dk2, lt2, accent1, accent2, accent3, accent4, accent5, accent6, hlink, folHlink).

### G. Bar and column
`c:barChart`, `c:bar3DChart`: `c:barDir` (bar, col), `c:grouping` (percentStacked, clustered, standard, stacked), `c:gapWidth` (0 to 500, absent 150), `c:overlap` (−100 to 100), `c:serLines`, `c:shape` (cone, coneToMax, box, cylinder, pyramid, pyramidToMax), `c:gapDepth`. Clustered, stacked, 100%.

### H. Line, area, stock
`c:lineChart`, `c:line3DChart`, `c:areaChart`, `c:area3DChart`: `c:grouping` (percentStacked, standard, stacked), `c:marker` (Office ignores it on the chart), `c:smooth`, `c:dropLines`, `c:hiLowLines`, `c:upDownBars` > `c:gapWidth`, `c:upBars`, `c:downBars`. `c:stockChart`: high-low-close, open-high-low-close, with volume.

### I. Pie, doughnut, pie of pie
`c:pieChart`, `c:pie3DChart`, `c:doughnutChart`, `c:ofPieChart`: `c:firstSliceAng` (0 to 360), `c:explosion` (`c15:explosion`, `c16:explosion`), `c:holeSize` (1 to 90, absent 10), `c:ofPieType` (pie, bar), `c:splitType` (cust, percent, pos, val; absent = the last third), `c:splitPos`, `c:custSplit` > `c:secondPiePt`, `c:secondPieSize` (5 to 200, absent 75), `c:gapWidth`, `c:serLines`.

### J. Scatter and bubble
`c:scatterChart` `c:scatterStyle` (line, lineMarker, marker, smooth, smoothMarker), `c:smooth`. `c:bubbleChart`: `c:bubbleScale` (0 to 300), `c:showNegBubbles`, `c:sizeRepresents` (area, w), `c:bubble3D` (`c15:bubble3D`, `c16:bubble3D`).

### K. Radar
`c:radarChart` `c:radarStyle` (standard, marker, filled).

### L. Surface
`c:surfaceChart` (contour), `c:surface3DChart`: `c:wireframe`, `c:bandFmts` > `c:bandFmt` `c:idx`.

### M. 3-D
`c:view3D`: `c:rotX` (−90 to 90), `c:rotY` (0 to 360), `c:rAngAx`, `c:perspective` (0 to 240, absent 30; twice the angle), `c:hPercent` (5 to 500, absent = automatic), `c:depthPercent` (20 to 2000). `c:floor`, `c:sideWall`, `c:backWall` with `c:thickness`. `a:scene3d`, `a:sp3d` on series (54).

### N. Newer kinds
- `cx:chartData` > `cx:data` `id` > `cx:numDim` `type` (val, x, y, size, colorVal), `cx:strDim` `type` (cat, colorStr, entityId) > `cx:f`, `cx:nf` `dir` (col, row), `cx:lvl` `ptCount` `formatCode` `name` > `cx:pt` `idx`. `cx:externalData` `autoUpdate`.
- `cx:chart` > `cx:title`, `cx:legend` `pos` (l, t, r, b) `align` (min, ctr, max) `overlay` > `cx:offset` `top` `left`; text `cx:tx` > `cx:txData` > `cx:v`, or `cx:rich`.
- `cx:plotArea` > `cx:plotAreaRegion` > `cx:plotSurface`, `cx:series` `layoutId` (boxWhisker, clusteredColumn, funnel, paretoLine, regionMap, sunburst, treemap, waterfall) `hidden` `ownerIdx` `uniqueId` `formatIdx` with `cx:dataId`, `cx:axisId`, `cx:dataPt` `idx`, `cx:spPr`.
- `cx:axis` `id` `hidden`: `cx:catScaling` `gapWidth`, `cx:valScaling` `min` `max` `majorUnit` `minorUnit` (each may be auto), `cx:units` `unit` (hundreds, thousands, tenThousands, hundredThousands, millions, tenMillions, hundredMillions, billions, trillions, percentage) > `cx:unitsLabel`, `cx:majorGridlines`, `cx:minorGridlines`, `cx:majorTickMarks`, `cx:minorTickMarks` `type` (in, out, cross, none), `cx:tickLabels`.
- `cx:dataLabels` `pos` (bestFit, b, ctr, inBase, inEnd, l, outEnd, r, t) > `cx:visibility` `seriesName` `categoryName` `value`, `cx:separator`, `cx:dataLabel` `idx`, `cx:dataLabelHidden`.
- `cx:layoutPr`: `cx:parentLabelLayout` (none, banner, overlapping), `cx:regionLabelLayout` (none, bestFitOnly, showAll), `cx:visibility` `connectorLines` `meanLine` `meanMarker` `nonoutliers` `outliers`, `cx:aggregation`, `cx:binning` `intervalClosed` (l, r) `underflow` `overflow` > `cx:binSize` or `cx:binCount`, `cx:statistics` `quartileMethod` (inclusive, exclusive), `cx:subtotals` > `cx:idx`.
- Map: `cx:geography` `projectionType` (mercator, miller, robinson, albers) `viewedRegionType` (dataOnly, postalCode, county, state, countryRegion, countryRegionList, world) `cultureLanguage` `cultureRegion` `attribution` > `cx:geoCache` `provider` > `cx:binary` or `cx:clear`; `cx:valueColors` (`cx:minColor`, `cx:midColor`, `cx:maxColor`), `cx:valueColorPositions` `count` (`cx:min`, `cx:mid`, `cx:max` > `cx:extremeValue`, `cx:number`, `cx:percent`). The cache keeps the map service's questions and answers, which hold the outlines to draw:
  - places `cx:geoLocationQueryResults` > `cx:geoLocationQueryResult` > `cx:geoLocationQuery`, `cx:geoLocations` > `cx:geoLocation` `latitude` `longitude` `entityName` `entityType` > `cx:address` `address1` `countryRegion` `adminDistrict1` `adminDistrict2` `postalCode` `locality` `isoCountryCode`;
  - outlines `cx:geoDataEntityQueryResults` > `cx:geoDataEntityQueryResult` > `cx:geoDataEntityQuery`, `cx:geoData` `entityId` `east` `west` `north` `south` > `cx:geoPolygons` > `cx:geoPolygon` `polygonId` `numPoints` `pcaRings`, `cx:copyrights`;
  - points `cx:geoDataPointToEntityQueryResults` > `cx:geoDataPointToEntityQueryResult` > `cx:geoDataPointQuery`, `cx:geoDataPointToEntityQuery`;
  - parts and parents `cx:geoChildEntitiesQueryResults` > `cx:geoChildEntitiesQueryResult` > `cx:geoChildEntitiesQuery` (`cx:geoChildTypes` > `cx:entityType`), `cx:geoChildEntities` > `cx:geoHierarchyEntity`; `cx:geoParentEntitiesQueryResults` > `cx:geoParentEntitiesQueryResult` > `cx:geoParentEntitiesQuery`, `cx:geoEntity`, `cx:geoParentEntity`.
  - Kinds of place: Address, AdminDistrict, AdminDistrict2, AdminDistrict3, Continent, CountryRegion, Locality, Ocean, Planet, PostalCode, Region, Unsupported.
- `cx:fmtOvrs` > `cx:fmtOvr` `idx`; `cx:clrMapOvr`; `cx:printSettings`; `cx:copyrights` > `cx:copyright`.
- Not in our item list, but in Microsoft's documents: `formatcode2`, `artifacts`, `dashboard`, `feature`, `entrypoint`, `transform`.
- Extensions carry a rule for when to drop them: never, onModelChange, onDataChange, always.
- In documents each comes inside `mc:AlternateContent`, whose fallback is a text or picture.

### O. Styles
- `cs:colorStyle` `meth` (cycle, withinLinear, acrossLinear, withinLinearReversed, acrossLinearReversed) `id`, colours, `cs:variation`.
- `cs:chartStyle` `id` > entries `cs:axisTitle`, `cs:categoryAxis`, `cs:chartArea`, `cs:dataLabel`, `cs:dataLabelCallout`, `cs:dataPoint`, `cs:dataPoint3D`, `cs:dataPointLine`, `cs:dataPointMarker`, `cs:dataPointWireframe`, `cs:dataTable`, `cs:downBar`, `cs:dropLine`, `cs:errorBar`, `cs:floor`, `cs:gridlineMajor`, `cs:gridlineMinor`, `cs:hiLoLine`, `cs:leaderLine`, `cs:legend`, `cs:plotArea`, `cs:plotArea3D`, `cs:seriesAxis`, `cs:seriesLine`, `cs:title`, `cs:trendline`, `cs:trendlineLabel`, `cs:upBar`, `cs:valueAxis`, `cs:wall`, each `mods` (allowNoFillOverride, allowNoLineOverride) with `cs:lnRef`, `cs:fillRef`, `cs:effectRef`, `cs:fontRef` (`idx`, `mods` ignoreCSTransforms), `cs:styleClr` `val` (auto), `cs:lineWidthScale`, `cs:spPr`, `cs:defRPr`, `cs:bodyPr`; `cs:dataPointMarkerLayout` `symbol` (circle, dash, diamond, dot, plus, square, star, triangle, x) `size`.
- Layout wishes: `cs:seriesAxis` and others with `visible` `majorTick` `minorTick` (cross, inside, none, outside, ninch) `labelPosition` (high, low, nextToAxis, none, ninch) `majorGridlines` `minorGridlines` `title`; `cs:dataSeries` `overlap` `gapWidth` `gapDepth` `doughnutHoleSize` `markerVisible` `hiloLines` `dropLines` `seriesLines`; `cs:dataLabels` `position` (center, insideEnd, insideBase, outsideEnd, ninch) `value` `seriesName` `categoryName` `legendKey` `percentage`; `cs:dataTable` `legendKeys` `horizontalBorder` `verticalBorder` `outlineBorder`; `cs:legend` `includeInLayout` `position` (right, top, left, bottom, ninch); `cs:title` `position` (above, overlay, off, ninch); `cs:trendline` `add` `equation` `rsquared`; `cs:view3D` `rotX` `rotY` `rAngAx` `perspective` `heightPercent` `depthPercent`. Values false, true, ninch.
- For `c:` charts Office seems to write the results into the chart; for `cx:` charts it uses the style when drawing.

### P. Shapes drawn in a chart
`c:userShapes` > `cdr:relSizeAnchor` (`cdr:from`, `cdr:to`) or `cdr:absSizeAnchor` (`cdr:from`, `cdr:ext` `cx` `cy`), `cdr:x`, `cdr:y` 0 to 1; `cdr:sp` `textlink` `fLocksText`, `cdr:txBody`, `cdr:cxnSp`, `cdr:pic`, `cdr:grpSp`, `cdr:graphicFrame`, `cdr:spPr`, `cdr:style`, `cdr:xfrm`; `cdr14:contentPart` (ink, 69; `cdr14:xfrm` `rot` `flipH` `flipV`, `cdr14:nvPr`).
- Names and locks in `cdr:cNvPr`, `cdr:cNvSpPr` (`txBox`), `cdr:cNvCxnSpPr` and their holders `cdr:nvSpPr`, `cdr:nvCxnSpPr`, `cdr:nvPicPr`, `cdr:nvGraphicFramePr`, `cdr:nvGrpSpPr`, `cdr14:nvContentPartPr`, `cdr14:cNvPr`, `cdr14:cNvContentPartPr` (`isComment`): only `hidden` and `txBox` may matter, and `descr` where a picture is missing. `cdr:grpSpPr` as in 56, `cdr:blipFill` `dpi` `rotWithShape` as in 51.

## Not in the file
- The automatic layout: sizes and places of title, legend, axes, plot area; gaps; what gives way when there's no room.
- Automatic scales: least and greatest value, step, number of ticks by size and font; the same for log and date axes; which categories are skipped; when labels are turned or wrapped.
- Automatic colours by number of series, style, and after the sixth; brightness of repeated ones; automatic markers, line widths, font colour.
- Best place for pie labels, leader lines, overlapping labels; treemap and sunburst layout, box statistics, bins, funnel.
- Curves of smoothed lines, pies, bubbles; trendline fitting and wording; rounding of numbers; local words ("Series 1", "Chart Title", "Other", "Axis Title").
- 3-D: projection, light, order; drawn as vectors or pixels.
- Rounding to dots: gridlines, bars, points, letters. Number and order of drawing steps; clip at the plot area.
- Language, decimal signs, and calendar of the computer.
- Maps need a service on the web.

## Where it can be set
On each element directly; group of series; `c:txPr` of the chart; `c:style`, chart style and colour parts; theme and `c:clrMapOvr`; document theme. Format pane in Word: Chart Area, Plot Area, Axis Options (bounds, units, crossing, reverse order, log scale, display units and their label, text or date axis, on or between tick marks, tick marks, interval between labels, label position, number), Series Options by kind (secondary axis, overlap, gap width and depth, column shape, first slice, explosion, hole size, split of the second plot, bubble size), Data Labels (contents, leader lines, legend key, separator, position, number), Legend, Trendline, Error Bars, Gridlines, Up/Down Bars, Data Table, 3-D Rotation (X, Y, right angle axes, autoscale, depth and height in percent), Alignment (vertical alignment, text direction, custom angle), Select Data (hidden and empty cells). For an axis the Effects page has no reflection.

## Works together with
- Size and place in the document (48, 49), groups with scaling (56), cut by cells and pages.
- Theme (25), fonts and replacement (4), East Asian and right-to-left text (63, 64).
- Fills, effects, lines (53, 54), pictures in bars (52), WordArt in titles (57).
- Embedded workbook (69): never read? Preview picture of old chart objects.
- Modes (2): a file without `mc:AlternateContent`, charts of `.doc` (OLE objects).
- 50 text around a chart. 51 cropped and recoloured pictures in bars and shapes. Also 05, 66, as their entries say.

## Extremes
- No series, no values, one point, one category, 255 series, 32000 points, all equal, all 0, all negative, very large and tiny, missing in the middle, `#N/A`, text as number.
- Chart of 1 cm, of a page; labels longer than the chart; 100 categories; multi-level categories of 3 to 4 levels.
- Min above max, steps larger than the range or thousands of steps, log axis with 0 or negative values, a date axis with days 0 to 61 (Excel counts a 29 February 1900) and with `c:date1904`, reversed, axes crossing outside.
- Combined kinds on two axes: each pair that Word allows. Stacked with negative values. 100% with a sum of 0.
- Pie with one slice, zero slices, negative values, hundreds; doughnut with ten rings.
- Every element deleted; manual layout partly given, overlapping, outside.
- Missing style parts, missing caches with formulas only, missing workbook, unknown extension.
- LibreOffice, Google Docs and other writers leave out elements that Office always writes.
- 3-D at 0°, 90°, perspective 0 and 240, thick walls.

## Questions for step 2
**Layout (A, E, F)**
1. How does Word place title, legend, axis titles, labels and plot area when nothing is given, for every position, size and font?
2. How do manual positions, `c:layoutTarget` and modes give places, and what happens when they don't fit?
3. What text, font, size and colour does each element get without settings? Which text settings does Word obey?
4. How are titles, legend entries, axis labels and data labels wrapped, turned, shortened or dropped?
5. In which order is everything drawn, and how does each coordinate round?

**Axes (C)**
6. Which scale and steps does Word choose for values, percent, log, dates, and for which sizes?
7. Which categories are labelled, and how are multi-level ones drawn?
8. Where do axes cross, and where do labels go, for each setting and reversed axes?
9. How does each number format print, in each language?

**Series (B, D, G to L)**
10. Which colours, lines and markers do series and points get, for each style, number of series and `c:varyColors`?
11. What do blanks, `#N/A`, hidden and filtered data do in every kind, for each `c:dispBlanksAs` and without it?
12. How are bars spaced and stacked, with gap, overlap, secondary axes, and negative values?
13. How are smoothed lines, areas, drop lines, high-low lines and up/down bars drawn?
14. How large is a pie, how do slices move, where do labels and leader lines go?
15. How does pie of pie split, place and join its two parts?
16. How large are bubbles; how is negative size shown?
17. How do radar axes, labels and filled forms look?
18. Which bands and colours do surfaces have?
19. How are trendlines and their equations computed, drawn and labelled?
20. What does each marker look like at each size?
21. Which kinds may be combined, and in which order are they drawn?

**3-D (M)**
22. What projection, size, light and colours do 3-D charts use, and is the result vector or pixels?

**Newer kinds (N)**
23. Does the reference Word draw all eight? Histogram and Pareto: how many bins, how wide, which end is closed, where is the total line? Box and whisker: quartiles for each `quartileMethod`, whisker ends, outliers, mean?
24. What is printed for a map without a network, and when is `fallbackImg` or the fallback used?

**Styles and shapes (O, P)**
25. When do `c:style`, `c14:style`, `cs:` parts and the theme change what's drawn in a `c:` chart?
26. Where do shapes drawn in a chart stand, and do they scale with it?
27. Which schema defaults does Word really use when elements are absent or have no `val`?
28. Does Word ever read the workbook or the formulas before printing?
29. What does Word do with extensions it doesn't know, and with a fallback ([02](02-compatibility-modes.md), question 5)?
30. How are error bars computed and drawn?
31. How are picture fills stretched and stacked?
32. Where are the tiles of a treemap and the rings of a sunburst, in which order, with zero, negative and missing values? Which labels are cut or dropped, for each `cx:parentLabelLayout`?
33. Where do bars, connecting lines and labels of waterfall and funnel stand, with subtotals and negative values? Which shapes and colours does a map get for each projection, region and colour scale?
34. What does `c:showDLblsOverMax` do with the label of a point above `c:max` or below `c:min`?
