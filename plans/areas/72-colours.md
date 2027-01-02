# 72. Colours
How a colour in the file becomes the colour on paper: fixed, automatic, theme and system colours, every change made to them, black and white, and the PDF. What is coloured is in each area: text [11](11-lines-and-colour.md), shading [22](22-paragraph-borders.md) and [33](33-cell-shading.md), fills [54](54-fills-effects.md), lines [53](53-shapes-lines-arrows.md), recoloured pictures [51](51-crop-rotate-recolour.md).

## Settings
**Word's own text, borders and shading**
- Six hex digits (`w:val`, `w:fill`, `w:color`), or `auto`.
- **Theme colour** `w:themeColor`, `w:themeFill`: `dark1`, `light1`, `dark2`, `light2`, `text1`, `background1`, `text2`, `background2`, `accent1`, `accent2`, `accent3`, `accent4`, `accent5`, `accent6`, `hyperlink`, `followedHyperlink`, `none`. Beside it the plain colour for programs without themes.
- **Tint and shade** `w:themeTint`, `w:themeShade`, `w:themeFillTint`, `w:themeFillShade`: 00 to FF. Microsoft: lightness in HSL; if both are there, tint counts.
- Highlight: 16 names (11). Shading by pattern mixes two colours (22). Colour of a content control `w15:color` (60).

**The document's map**, `w:clrSchemeMapping`: `w:bg1`, `w:t1`, `w:bg2`, `w:t2`, `w:accent1`, `w:accent2`, `w:accent3`, `w:accent4`, `w:accent5`, `w:accent6`, `w:hyperlink`, `w:followedHyperlink`, each one of the theme's twelve. Microsoft: an absent `w:t1` is dark1, `w:t2` dark2. A chart or a drawing may map anew: `a:clrMap`, `a:overrideClrMapping`, `c:clrMapOvr`, `cx:clrMapOvr` (`bg1`, `tx1`, `bg2`, `tx2`, accents, `hlink`, `folHlink`).

**Drawings, charts, SmartArt** (and text effects, the same names with `w14:`)
- `a:srgbClr` `val`; `a:scrgbClr` `r` `g` `b` (linear, percent); `a:hslClr` `hue` `sat` `lum`; `a:sysClr` `val` `lastClr`; `a:schemeClr` `val`; `a:prstClr` `val` (required).
- Scheme: bg1, tx1, bg2, tx2, accent1, accent2, accent3, accent4, accent5, accent6, hlink, folHlink, phClr (the colour given by the style's user), dk1, lt1, dk2, lt2.
- System: scrollBar, background, activeCaption, inactiveCaption, menu, window, windowFrame, menuText, windowText, captionText, activeBorder, inactiveBorder, appWorkspace, highlight, highlightText, btnFace, btnShadow, grayText, btnText, inactiveCaptionText, btnHighlight, 3dDkShadow, 3dLight, infoText, infoBk, hotLight, gradientActiveCaption, gradientInactiveCaption, menuHighlight, menuBar.
- Named: aliceBlue, antiqueWhite, aqua, aquamarine, azure, beige, bisque, black, blanchedAlmond, blue, blueViolet, brown, burlyWood, cadetBlue, chartreuse, chocolate, coral, cornflowerBlue, cornsilk, crimson, cyan, dkBlue, dkCyan, dkGoldenrod, dkGray, dkGreen, dkKhaki, dkMagenta, dkOliveGreen, dkOrange, dkOrchid, dkRed, dkSalmon, dkSeaGreen, dkSlateBlue, dkSlateGray, dkTurquoise, dkViolet, deepPink, deepSkyBlue, dimGray, dodgerBlue, firebrick, floralWhite, forestGreen, fuchsia, gainsboro, ghostWhite, gold, goldenrod, gray, green, greenYellow, honeydew, hotPink, indianRed, indigo, ivory, khaki, lavender, lavenderBlush, lawnGreen, lemonChiffon, ltBlue, ltCoral, ltCyan, ltGoldenrodYellow, ltGray, ltGreen, ltPink, ltSalmon, ltSeaGreen, ltSkyBlue, ltSlateGray, ltSteelBlue, ltYellow, lime, limeGreen, linen, magenta, maroon, medAquamarine, medBlue, medOrchid, medPurple, medSeaGreen, medSlateBlue, medSpringGreen, medTurquoise, medVioletRed, midnightBlue, mintCream, mistyRose, moccasin, navajoWhite, navy, oldLace, olive, oliveDrab, orange, orangeRed, orchid, paleGoldenrod, paleGreen, paleTurquoise, paleVioletRed, papayaWhip, peachPuff, peru, pink, plum, powderBlue, purple, red, rosyBrown, royalBlue, saddleBrown, salmon, sandyBrown, seaGreen, seaShell, sienna, silver, skyBlue, slateBlue, slateGray, snow, springGreen, steelBlue, tan, teal, thistle, tomato, turquoise, violet, wheat, white, whiteSmoke, yellow, yellowGreen, darkBlue, darkCyan, darkGoldenrod, darkGray, darkGrey, darkGreen, darkKhaki, darkMagenta, darkOliveGreen, darkOrange, darkOrchid, darkRed, darkSalmon, darkSeaGreen, darkSlateBlue, darkSlateGray, darkSlateGrey, darkTurquoise, darkViolet, lightBlue, lightCoral, lightCyan, lightGoldenrodYellow, lightGray, lightGrey, lightGreen, lightPink, lightSalmon, lightSeaGreen, lightSkyBlue, lightSlateGray, lightSlateGrey, lightSteelBlue, lightYellow, mediumAquamarine, mediumBlue, mediumOrchid, mediumPurple, mediumSeaGreen, mediumSlateBlue, mediumSpringGreen, mediumTurquoise, mediumVioletRed, dkGrey, dimGrey, dkSlateGrey, grey, ltGrey, ltSlateGrey, slateGrey. Office also takes `transparent`, as white.
- Changes, in file order: `a:tint`, `a:shade`, `a:comp`, `a:inv`, `a:gray`, `a:alpha`, `a:alphaOff`, `a:alphaMod`, `a:hue`, `a:hueOff`, `a:hueMod`, `a:sat`, `a:satOff`, `a:satMod`, `a:lum`, `a:lumOff`, `a:lumMod`, `a:red`, `a:redOff`, `a:redMod`, `a:green`, `a:greenOff`, `a:greenMod`, `a:blue`, `a:blueOff`, `a:blueMod`, `a:gamma`, `a:invGamma`. Percentages as "50%" or in thousandths; `a:hue` and `a:hueOff` are angles. Over 100%, below 0, the same twice. Shared types: `a:CT_Percentage/`. Microsoft: a child `a:sat` or `a:lum` beats the attribute and may give an unexpected colour; `a:lumOff` is "not supported" though Word's own colours use it.
- Word's menu writes accents 80, 60 and 40% lighter, 25 and 50% darker (`a:lumMod` with `a:lumOff`; in text `w:themeTint`, `w:themeShade`).

**Old drawings (VML)**: names and functions are in [57](57-vml-wordart-watermarks.md). **Equations** take the text's colour. **Pictures and metafiles** have their own, [52](52-picture-formats.md).

**Black and white**
- Shapes and pictures, `bwMode`: clr, auto, gray, ltGray, invGray, grayWhite, blackGray, blackWhite, black, white, hidden.
- VML, `o:bwmode`, `o:bwpure`, `o:bwnormal`: color, auto, grayScale, lightGrayScale, inverseGray, grayOutline, highContrast, black, white, undrawn, blackTextAndLines.
- `w:printColBlack` ([3](03-layout-options.md)): colours print black.

## Not in the file
- **Automatic:** black or white by what's behind; which backgrounds count is in [11](11-lines-and-colour.md). For borders and shading, which colour.
- Arithmetic: linear light or not, hue and lightness formulas, rounding after each change or once, cutting off at 0 and 255.
- Conversion for the PDF: colour space, number of decimals, black as grey or RGB, profile, PDF/A's output intent.
- Colours with transparency: page group, mixing in which space.
- The printer's grey or black-and-white setting; Windows' colours and contrast themes; Word's dark page, which changes `auto` on screen.
- Theme missing: Office's built-in one, and of which year.

## Where it can be set
Everywhere a colour stands, direct, in styles, table styles, numbering, theme, shape and chart styles, colour parts of charts and SmartArt. Design > Colors changes the theme; More Colors gives RGB or HSL; the pipette RGB.

## Works together with
- 25 theme and which level wins. 11, 12, 13, 22, 32, 33, 43 text, borders, shading, background. 34 a style's colour under direct `auto`. 26, 27 labels.
- 51, 52 duotone, icons, pictures beside fills of the same colour. 53, 54 lines, fills, gradients, shadows. 57 old drawings. 67, 68 series and node colours made by changes. 73 text in drawings. 69 pens and controls.
- 58, 59 link colours. 61 authors' colours. 66 equations. 70 palette numbers in `.doc`. 74 background option, colour printers, PDF/A.

## Extremes
- Each change at 0, 1 thousandth, 50, 99.999, 100, 200, 1000% and negative; on black, white, greys, full red, and colours one step off grey.
- Chains of 2 to 10 changes in every order; `a:comp`, `a:inv`, `a:gray` among them; `a:gamma` without `a:invGamma`.
- `w:themeTint` 00 and FF, both with shade; theme colour that disagrees with the plain one; `none`.
- A map that sends everything to one colour, swaps dark and light, or is missing; an override in a chart in a document with a map.
- Unknown names, 3, 4, 8 digits, `#`, small letters; `phClr` with no style; `sysClr` without `lastClr`.
- Theme missing, damaged, with two of twelve colours absent.

## Questions for step 2
1. What colour does Word print for every kind of colour, and for each change alone, at all values? Our notes cover `tint`, `shade`, `lumMod`, `lumOff`, `satMod`.
2. How do pairs and chains of changes combine and round, and does their order matter?
3. Do our formulas for `w:themeTint` and `w:themeShade` hold for borders, underlines, shading, background and controls too?
4. Does `sysClr` use `val` or `lastClr`? What do unknown names, missing values and `transparent` give?
5. Which wins when plain and theme colour disagree, for each element that has both?
6. What do the map, a chart's override and a missing map give, for each of the twelve names?
7. What does Word use without a theme, or for a colour the theme lacks?
8. In which colour space and with how many decimals is each colour written: text, lines, fills, gradients, transparent ones, pictures? Does the same RGB always look the same?
9. Do `bwMode`, `o:bwmode`, `o:bwpure` and `o:bwnormal` ever change a page, in PDF or on a printer without colour?
10. What colour are automatic borders, shadings, patterns and lines, on each background?
11. Are text effects' colours (`w14:`) reckoned like those of shapes?
12. Does PDF/A change any colour?
