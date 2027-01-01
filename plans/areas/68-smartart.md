# 68. SmartArt
Diagrams laid out by Office: what's stored, what's drawn, and when Word lays them out again. Also bullets of drawing text. Place and size: 48, 49. Shapes: [53](53-shapes-lines-arrows.md), colours and effects: [54](54-fills-effects.md). Old diagrams (Word 2002, 2003) are VML groups, [57](57-vml-wordart-watermarks.md).

## Settings
`a:graphicData` > `dgm:relIds` `r:dm` `r:lo` `r:qs` `r:cs`: parts for data, layout, style, colours.

**The saved drawing,** `dsp:drawing` (found by `dsp:dataModelExt` `relId` `minVer` in the data part): the finished shapes.
- `dsp:spTree` > `dsp:sp` `modelId`, `dsp:grpSp` (`dsp:CT_GroupShape/`): `dsp:nvSpPr`, `dsp:cNvPr` `id` `hidden`, `dsp:cNvSpPr` `txBox`, `dsp:nvGrpSpPr`, `dsp:cNvGrpSpPr`, `dsp:grpSpPr`, `dsp:spPr` `bwMode`, `dsp:style`, `dsp:txBody`, and a frame for the text alone, `dsp:txXfrm` `rot` `flipH` `flipV`.
- Absent in files from Word 2007 and other programs: then only the layout gives the drawing.

**Data,** `dgm:dataModel`
- `dgm:ptLst` > `dgm:pt` `modelId` `type` (node, asst, doc, pres, parTrans, sibTrans) `cxnId` > `dgm:prSet`, `dgm:spPr`, `dgm:t`. `dgm:cxnLst` > `dgm:cxn` `modelId` `type` (parOf, presOf, presParOf, unknownRelationship) `srcId` `destId` `srcOrd` `destOrd` `parTransId` `sibTransId` `presId`.
- `dgm:prSet`: `presAssocID` `presName` `presStyleLbl` `presStyleIdx` `presStyleCnt` `loTypeId` `loCatId` `qsTypeId` `qsCatId` `csTypeId` `csCatId` `coherent3DOff` `phldrT` `phldr` and the user's changes `custAng` `custFlipVert` `custFlipHor` `custSzX` `custSzY` `custScaleX` `custScaleY` `custT` `custLinFactX` `custLinFactY` `custLinFactNeighborX` `custLinFactNeighborY` `custRadScaleRad` `custRadScaleInc`; `dgm:presLayoutVars`, `dgm:style`.
- `dgm:bg` (background), `dgm:whole` (outline and effects of the whole). `dgm14:recolorImg` `val`, `dgm14:cNvPr`. `dgm1612:spPr`, `dgm1612:lstStyle`, `dgm1611:autoBuNodeInfoLst` > `dgm1611:autoBuNodeInfo` `lvl` `ptType` (sibTrans, parTrans) > `dgm1611:buPr` `prefix` `leadZeros`: pictures, numbers and looks of newer layouts.

**Layout,** `dgm:layoutDef` `uniqueId` `minVer` `defStyle`, many built in (List, Process, Cycle, Hierarchy, Relationship, Matrix, Pyramid, Picture, Office.com). `dgm:title`, `dgm:desc`, `dgm:catLst` > `dgm:cat` `pri` and the header parts (`dgm:layoutDefHdr`, `dgm:styleDefHdr`, `dgm:colorsDefHdr`, each in its list `dgm:layoutDefHdrLst`, `dgm:styleDefHdrLst`, `dgm:colorsDefHdrLst`, with `resId`) only fill the gallery. `dgm:sampData`, `dgm:styleData`, `dgm:clrData` (`dgm:CT_SampleData/`) `useDef` are samples for it.
- `dgm:layoutNode` `name` `styleLbl` `chOrder` (b, t) `moveWith`; `dgm:forEach` `ref` and `dgm:presOf` with `axis` (self, ch, des, desOrSelf, par, ancst, ancstOrSelf, followSib, precedSib, follow, preced, root, none) `ptType` (all, doc, node, norm, nonNorm, asst, nonAsst, parTrans, pres, sibTrans) `hideLastTrans` `st` `cnt` `step`; `dgm:choose` > `dgm:if` `func` (cnt, pos, revPos, posEven, posOdd, var, depth, maxDepth) `arg` (none, orgChart, chMax, chPref, bulEnabled, dir, hierBranch, animOne, animLvl, resizeHandles) `op` (equ, neq, gt, lt, gte, lte) `val`, `dgm:else`.
- `dgm:varLst` (`dgm:CT_LayoutVariablePropertySet/`): `dgm:orgChart`, `dgm:chMax`, `dgm:chPref` (−1 and up), `dgm:bulletEnabled`, `dgm:dir` (norm, rev), `dgm:hierBranch` (l, r, hang, std, init), `dgm:animOne` (none, one, branch), `dgm:animLvl` (none, lvl, ctr), `dgm:resizeHandles` (exact, rel).
- `dgm:alg` `type` (composite, conn, cycle, hierChild, hierRoot, pyra, lin, sp, tx, snake) `rev` > `dgm:param` `type` `val`. Kinds: horzAlign, vertAlign, chDir, chAlign, secChAlign, linDir, secLinDir, stElem, bendPt, connRout, begSty, endSty, dim, rotPath, ctrShpMap, nodeHorzAlign, nodeVertAlign, fallback, txDir, pyraAcctPos, pyraAcctTxMar, txBlDir, txAnchorHorz, txAnchorVert, txAnchorHorzCh, txAnchorVertCh, parTxLTRAlign, parTxRTLAlign, shpTxLTRAlignCh, shpTxRTLAlignCh, autoTxRot, grDir, flowDir, contDir, bkpt, off, hierAlign, bkPtFixedVal, stBulletLvl, stAng, spanAng, ar, lnSpPar, lnSpAfParP, lnSpCh, lnSpAfChP, rtShortDist, alignTx, pyraLvlNode, pyraAcctBkgdNode, pyraAcctTxNode, srcNode, dstNode, begPts, endPts.
  - Defaults (MS-OI29500): alignTx true, ar 0, autoTxRot upr, begSty noArr, bendPt def, bkPtFixedVal 2, bkpt endCnv, chAlign l, chDir horz, connRout stra, contDir sameDir, ctrShpMap none, dim 2D, endSty arr, fallback 1D, flowDir row, grDir tL, hierAlign tCtrCh, horzAlign ctr, linDir fromL, lnSpAfChP 15, lnSpAfParP 35, lnSpCh 90, lnSpPar 90, nodeHorzAlign ctr, nodeVertAlign mid, off off, parTxLTRAlign ctr, parTxRTLAlign ctr, pyraAcctPos bef, pyraAcctTxMar step, rotPath none, rtShortDist true, secChAlign none, secLinDir none, shpTxLTRAlignCh l, shpTxRTLAlignCh r, spanAng 360 (−360 to 360), stAng 0, stBulletLvl 2, stElem node, txAnchorHorz none, txAnchorHorzCh none, txAnchorVert mid, txAnchorVertCh t, txBlDir horz, txDir fromT, vertAlign mid.
  - Values: horizontal l, ctr, r, none; vertical t, mid, b, none, top, center, bottom; child direction horz, vert, alignment t, b, l, r, second none, t, b, l, r; linear fromL, fromR, fromT, fromB, second none, fromL, fromR, fromT, fromB; start node, trans; path none, alongPath; centre none, fNode; bend beg, def, end; routing stra, bend, curve, longCurve; heads auto, arr, noArr; dimension 1D, 2D, cust, fallback 1D, 2D; points auto, bCtr, ctr, midL, midR, tCtr, bL, bR, tL, tR, radial; node l, ctr, r and t, mid, b; text fromT, fromB, horz, vert, none, ctr, t, mid, b, l, ctr, r, none, upr, grav; pyramid bef, aft, step, stack; snake tL, tR, bL, bR, row, col, revDir, sameDir, endCnv, bal, fixed, ctr, off; hierarchy tL, tR, tCtrCh, tCtrDes, bL, bR, bCtrCh, bCtrDes, lT, lB, lCtrCh, lCtrDes, rT, rB, rCtrCh, rCtrDes.
- `dgm:constrLst` > `dgm:constr` `type` `for` `forName` `ptType` `refType` `refFor` `refForName` `refPtType` `op` (none, equ, gte, lte) `val` `fact`. Reach: self, ch, des. Kinds: none, alignOff, begMarg, bendDist, begPad, b, bMarg, bOff, ctrX, ctrXOff, ctrY, ctrYOff, connDist, diam, endMarg, endPad, h, hArH, hOff, l, lMarg, lOff, r, rMarg, rOff, primFontSz, pyraAcctRatio, secFontSz, sibSp, secSibSp, sp, stemThick, t, tMarg, tOff, userA, userB, userC, userD, userE, userF, userG, userH, userI, userJ, userK, userL, userM, userN, userO, userP, userQ, userR, userS, userT, userU, userV, userW, userX, userY, userZ, w, wArH, wOff.
- `dgm:ruleLst` > `dgm:rule` `type` `for` `val` `fact` `max`: what shrinks first when there's no room.
- `dgm:shape` `type` (any shape, or none, conn) `rot` `r:blip` `zOrderOff` `hideGeom` `lkTxEntry` `blipPhldr` > `dgm:adjLst` > `dgm:adj` `idx` `val`.

**Style,** `dgm:styleDef` > `dgm:scene3d`, `dgm:styleLbl` `name` > `dgm:scene3d`, `dgm:sp3d` (`z` `extrusionH` `contourW` `prstMaterial`), `dgm:txPr`, `dgm:style` (references to the theme).
**Colours,** `dgm:colorsDef` > `dgm:styleLbl` > `dgm:fillClrLst`, `dgm:linClrLst`, `dgm:effectClrLst`, `dgm:txLinClrLst`, `dgm:txFillClrLst`, `dgm:txEffectClrLst`, each `meth` (span, cycle, repeat) `hueDir` (cw, ccw; Office ignores it).

**Text,** `dsp:txBody` and `dgm:t`: DrawingML text, with every setting and value listed in [67, part F](67-charts.md#f-text) (not repeated here, so `scope.py area 68` shows them with `?`). Here also
- bullets: `a:buNone`, `a:buChar` `char`, `a:buAutoNum` `startAt` (1 to 32767) `type`, `a:buBlip`; colour `a:buClr`, `a:buClrTx`; size `a:buSzPct` (25 to 400%), `a:buSzPts`, `a:buSzTx`; font `a:buFont`, `a:buFontTx`. Numbers: alphaLcParenBoth, alphaUcParenBoth, alphaLcParenR, alphaUcParenR, alphaLcPeriod, alphaUcPeriod, arabicParenBoth, arabicParenR, arabicPeriod, arabicPlain, romanLcParenBoth, romanUcParenBoth, romanLcParenR, romanUcParenR, romanLcPeriod, romanUcPeriod, circleNumDbPlain, circleNumWdBlackPlain, circleNumWdWhitePlain, arabicDbPeriod, arabicDbPlain, ea1ChsPeriod, ea1ChsPlain, ea1ChtPeriod, ea1ChtPlain, ea1JpnChsDbPeriod, ea1JpnKorPlain, ea1JpnKorPeriod, arabic1Minus, arabic2Minus, hebrew2Minus, thaiAlphaPeriod, thaiAlphaParenR, thaiAlphaParenBoth, thaiNumPeriod, thaiNumParenR, thaiNumParenBoth, hindiAlphaPeriod, hindiNumPeriod, hindiNumParenR, hindiAlpha1Period.
- links, `a:hlinkClick`, `a:hlinkMouseOver` with `r:id`, `action`, `invalidUrl`: coloured and underlined by being there;
- marks of the spelling check on letters, `dirty`, `err`, `noProof`, `smtClean`, `smtId`, and `bmk`: nothing to see, unless they cut text;
- tabs, levels, spacing in percent, columns; equations `a14:m`; fields `a:fld` `type`.

## Not in the file
- Which wins: the saved drawing or a fresh layout; when Word lays out again (on opening, resizing, missing or old drawing, other fonts).
- The ten layout methods and their arithmetic; order of rules; font size that fits all shapes alike, in whole points, down to the rule's lowest (often 5 pt).
- DrawingML line breaking and line height, which differ from Word's: percent spacing of the font's height, first line, no space before the first paragraph, hanging punctuation, kerning.
- Automatic insets that follow the font size; turning text upright.
- Placeholder text "[Text]": never printed?
- Scaling of the saved drawing to `wp:extent`. Rounding. Cut at the frame?

## Where it can be set
Data of each point, `dgm:spPr` and `custT` changes by hand, style and colour parts, theme, theme overrides. Word: SmartArt Design (176 layouts, 38 colour sets and 14 styles in the reference Word; right to left, add shape, bullet, assistant, promote, demote, reset), Format (change shape, larger, smaller, edit in 2-D), Text pane.

## Works together with
- Size, place, wrapping (48, 49, 50); groups (56). Theme fonts and colours (25). Fonts missing (4).
- Pictures in points (51, 52); effects and 3-D on many shapes (54).
- Right-to-left and East Asian text (63, 64). Modes (2): 11 saves a picture instead.
- 53 shapes and their text room. 55 the same insets and places for text. Also 05, 66, as their entries say.

## Extremes
- No points, one, hundreds; empty text, very long words, many levels; deeper than the layout shows.
- Frame resized after saving; frame 0; frame other than the saved drawing's size.
- Saved drawing missing, damaged, or different from the data; data without layout, unknown layout or style.
- Several picture points, missing pictures; shapes changed, moved, turned, mirrored by hand; 3-D scenes that turn the whole.
- Organisation chart with assistants and each hanging style; direction reversed.
- Text at the smallest size that still doesn't fit.
- SmartArt in a header, a cell, a text box, a group; files by LibreOffice, Google Docs and Word 2007.

## Questions for step 2
1. Does Word always print `dsp:drawing` when it's there? What if data, fonts, theme or size changed since?
2. When the drawing is missing, what does Word print, and does it need the layout part or its own copy by `uniqueId`?
3. How is the saved drawing placed and scaled in the frame, and is anything cut?
4. Where does text stand in `dsp:sp`: `dsp:txXfrm`, insets, `anchor`, `rot`, upright text?
5. How does DrawingML text break lines, measure heights, space paragraphs and round, compared with Word text? At which positions do letters print?
6. What do `a:spcPct`, `a:spcPts`, `a:lnSpc`, `a:normAutofit` and `fontAlgn` do exactly?
7. How are bullets, numbers, tabs, indents and levels placed, and how is every `a:buAutoNum` kind written?
8. Which settings of drawing text does Word ignore (columns, overflow, `kumimoji`, `normalizeH`, `hangingPunct`, `eaLnBrk`)?
9. How does text size fit its shape, and is it saved or worked out?
10. For each of the ten methods, without `dsp:drawing`: which places, sizes and common letter size come from its parameters, and how do constraints and rules change them?
11. How do colour and style parts give each shape its look when laid out again?
12. Do `dgm:bg` and `dgm:whole` print?
13. Is placeholder text or an empty picture point ever printed?
14. Do `custScaleX` and the other changes add up as the standard says?
15. How are connectors and arrows between shapes routed?
16. Do built-in layouts in Word differ from the definition in the file?
17. Does right-to-left setting mirror the saved drawing?
18. What does Word print for the VML diagrams of older versions?
19. When does a link colour and underline drawing text: with an empty or broken target, for `a:hlinkMouseOver` too?
20. Do marks such as `dirty`, `err` or `bmk` cut drawing text into pieces, and move letters?
