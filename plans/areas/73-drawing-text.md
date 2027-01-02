# 73. Text inside shapes, charts and SmartArt
DrawingML text (`a:p`, `a:r`): another way of writing text than Word's, with its own line breaks and heights. Charts, SmartArt, pasted PowerPoint shapes and tables ([56](56-groups-canvases.md)) use it. Word's own text boxes hold Word text and are [55](55-text-boxes.md); both share `bodyPr`. Warped text is [57](57-vml-wordart-watermarks.md).

## Settings
**Holders:** `c:txPr`, `c:rich`, `cx:txPr`, `cx:rich`, `cdr:txBody`, `cs:bodyPr`, `cs:defRPr` ([67](67-charts.md)); `dsp:txBody`, `dgm:t`, `dgm:txPr` ([68](68-smartart.md)); `a:txBody`, `a:txSp` (56).

**Body**, `a:bodyPr`
- `rot` (Word follows it only since 2022; −90 to 90° for chart labels), `upright`. `vert`: horz, vert, vert270, wordArtVert, eaVert, mongolianVert, wordArtVertRtl.
- `wrap`: none, square. Insets `lIns`, `rIns` (absent 91440 EMU), `tIns`, `bIns` (45720). `anchor`: t, ctr, b, just, dist; `anchorCtr`.
- `vertOverflow`: overflow, ellipsis, clip. `horzOverflow`: overflow, clip.
- Columns `numCol` (1 to 16), `spcCol`, `rtlCol`.
- `spcFirstLastPara`, `compatLnSpc`, `forceAA`, `fromWordArt`; `a:prstTxWarp`, `a:scene3d`, `a:sp3d`, `a:flatTx`.
- Fitting: `a:noAutofit`; `a:normAutofit` `fontScale` `lnSpcReduction`; `a:spAutoFit`; none.

**Levels**, `a:lstStyle`: `a:lvl1pPr`, `a:lvl2pPr`, `a:lvl3pPr`, `a:lvl4pPr`, `a:lvl5pPr`, `a:lvl6pPr`, `a:lvl7pPr`, `a:lvl8pPr`, `a:lvl9pPr`, chosen by `lvl` 0 to 8; `a:defPPr` (Office ignores it).

**Paragraph**, `a:p` > `a:pPr`
- `algn`: l, ctr, r, just, justLow, dist, thaiDist. `marL` (absent 0), `marR`, `indent` (absent 0) in EMU. `rtl`.
- Spacing `a:lnSpc`, `a:spcBef`, `a:spcAft`, each `a:spcPct` (0 to 13200%) or `a:spcPts` (0 to 1584 pt).
- Tabs `a:tabLst` > `a:tab` `pos` `algn` (l, ctr, r, dec); `defTabSz` (absent 914400 EMU).
- `fontAlgn`: auto, t, ctr, base, b. Line breaks `eaLnBrk` (absent on: East Asian rules), `latinLnBrk` (absent off), `hangingPunct` (absent on).
- **Bullets:** `a:buNone`; `a:buChar` `char`; `a:buAutoNum` `startAt` (1 to 32767) `type`; `a:buBlip`. Colour `a:buClr`, `a:buClrTx`; size `a:buSzPct` (25 to 400%), `a:buSzPts`, `a:buSzTx`; font `a:buFont`, `a:buFontTx`.
  - Numbers: alphaLcParenBoth, alphaUcParenBoth, alphaLcParenR, alphaUcParenR, alphaLcPeriod, alphaUcPeriod, arabicParenBoth, arabicParenR, arabicPeriod, arabicPlain, romanLcParenBoth, romanUcParenBoth, romanLcParenR, romanUcParenR, romanLcPeriod, romanUcPeriod, circleNumDbPlain, circleNumWdBlackPlain, circleNumWdWhitePlain, arabicDbPeriod, arabicDbPlain, ea1ChsPeriod, ea1ChsPlain, ea1ChtPeriod, ea1ChtPlain, ea1JpnChsDbPeriod, ea1JpnKorPlain, ea1JpnKorPeriod, arabic1Minus, arabic2Minus, hebrew2Minus, thaiAlphaPeriod, thaiAlphaParenR, thaiAlphaParenBoth, thaiNumPeriod, thaiNumParenR, thaiNumParenBoth, hindiAlphaPeriod, hindiNumPeriod, hindiNumParenR, hindiAlpha1Period.

**Letters**, `a:rPr` in `a:r`, `a:fld`, `a:br`; `a:endParaRPr`; `a:defRPr`; the text in `a:t`
- `sz` in hundredths of a point, 100 to 400000 (absent 1800), `b`, `i`, `cap` (none, small, all), `spc`, `kern` (absent: none), `baseline` in percent, below 0 lowered.
- `u`: none, words, sng, dbl, heavy, dotted, dottedHeavy, dash, dashHeavy, dashLong, dashLongHeavy, dotDash, dotDashHeavy, dotDotDash, dotDotDashHeavy, wavy, wavyHeavy, wavyDbl; its line `a:uLn`, `a:uLnTx`, and fill `a:uFill`, `a:uFillTx`. `strike`: noStrike, sngStrike, dblStrike.
- Outline `a:ln`, fills and effects ([54](54-fills-effects.md)), `a:highlight`.
- Fonts `a:latin`, `a:ea`, `a:cs`, `a:sym`: `typeface` (also `+mj-lt`, `+mn-lt`, `+mj-ea`, `+mn-ea`, `+mj-cs`, `+mn-cs`), `pitchFamily`, `charset` (both help to replace a missing font), `panose` (not used).
- `lang`, `altLang`, `kumimoji`, `normalizeH`, `a:rtl`.
- Links `a:hlinkClick`, `a:hlinkMouseOver` with `r:id`, `action`, `invalidUrl`; `ahyp:hlinkClr` `val` (hlink, tx): the theme's link colour or the text's own.
- Marks that only matter if they cut text: `dirty`, `err`, `noProof`, `smtClean`, `smtId`, `bmk`.

**Fields**, `a:fld` `type`: `slidenum`, `datetime`, `datetime1` to `datetime13`, `datetimeFigureOut`, `uaqdatetime1` to `uaqdatetime7`; in charts the label fields of [67](67-charts.md). **Equations**, `a14:m`.

**Where missing values come from** (Microsoft): the paragraph's level in `a:lstStyle`, then the theme's `a:objectDefaults`, then the schema. Charts put `c:txPr` of the chart first, SmartArt its style.

## Not in the file
- Whether looks, line breaks, tabs and spacing follow the same rules as Word's text: to compare, setting by setting.
- Line height from the font: which of its values, and how percent spacing scales it; the first line; whether space before the first and after the last paragraph is dropped.
- Places of letters: on dots or free; kerning, ligatures, justified lines.
- Where lines break; whether there's hyphenation.
- Common letter size of SmartArt; automatic turning and shortening of chart labels ([67](67-charts.md)).
- Replacement fonts, and fallback for letters a font lacks.
- When effects or a slant turn text into outlines or pixels.

## Where it can be set
Direct, in the level, the chart or SmartArt part, shape style `a:fontRef`, theme. Word: Home tab on marked text, Format pane > Text Options (fill, outline, effects, vertical alignment, text direction, custom angle, autofit, margins, columns), SmartArt's text pane.

## Works together with
- 55 insets, places and directions. 53 a shape's text room. 54 fills, outlines, shadows on letters. 56 pasted shapes, groups: letters scale or not. 57 warp.
- 67 titles, labels, legends; 68 nodes. 72 colours. 25 theme fonts.
- 4, 5 heights and missing fonts.
- 63, 64, 65 scripts. 66 equations. 69 objects with text. 74 text as pictures in PDF.

## Extremes
- No text, one empty paragraph, only breaks, `a:endParaRPr` of another size; a word wider than the room; 1 pt and 4000 pt.
- Line spacing 0%, 10%, 90%, 100%, 300%, 0 pt, 1584 pt; mixed sizes in a line; raised letters by 400%.
- Insets larger than the shape, negative; text much longer than the shape with every overflow and fitting; `fontScale` 1% and 25%.
- Nine levels, bullet with no indent, indent left of the edge, numbers from 32767, numbers of a level restarted.
- 16 columns; every `vert` with turned and mirrored shapes.
- Tabs past the edge, 32 tabs; decimal tabs without a sign.
- Right-to-left paragraph with Latin words; missing theme font; private letters with `a:sym`.

## Questions for step 2
1. How high is a line, for each font, mix of sizes, and `a:spcPct` or `a:spcPts`? Where does its baseline stand?
2. How are space before and after counted, at the top, the bottom and between, with `spcFirstLastPara` and `compatLnSpc`?
3. Where do lines break, compared with Word text? Is there hyphenation, hanging punctuation?
4. At which positions are letters printed, with `kern`, `spc`, alignment, and in turned text?
5. Where does the block stand for each `anchor`, `anchorCtr`, `vert`, `rot`, `upright` and inset?
6. What does each `vertOverflow` and `horzOverflow` leave out?
7. Does Word work out `a:normAutofit` and `a:spAutoFit` again, or use the saved numbers? How does it round `fontScale`?
8. How are columns filled?
9. How are bullets and numbers placed, sized, coloured and written, for each kind and level?
10. How do tabs work, and the default ones?
11. Which size, place and shape have `cap`, `baseline`, each `u` and each `strike`?
12. Which settings does Word ignore (`kumimoji`, `normalizeH`, `latinLnBrk`, `eaLnBrk`, `forceAA`, `a:highlight`, `a:rtl`)?
13. In which order are missing values looked up, in charts, SmartArt and pasted shapes?
14. When does a link colour and underline its text: with an empty or broken target, for `a:hlinkMouseOver` too, with each `ahyp:hlinkClr`?
15. Do `dirty`, `err`, `bmk`, `lang` or equal runs cut text and move letters?
16. What prints for each `a:fld`: the saved text or a new one?
17. How are missing fonts and letters replaced, and does `pitchFamily` or `charset` count?
18. Is this text the same in a chart, SmartArt, a group and a pasted shape?
