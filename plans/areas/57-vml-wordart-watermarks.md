# 57. VML, WordArt, watermarks
Drawings in the old VML form, warped text (old and new WordArt), watermarks and horizontal rules. How VML objects are placed and wrapped is in [49](49-floating-position.md) and [50](50-text-wrapping.md), their text in [55](55-text-boxes.md), groups in [56](56-groups-canvases.md), pictures in [51](51-crop-rotate-recolour.md), objects in [69](69-embedded-objects.md). Text effects without warp (`w14:`) are area 13.

Documents: 1.2% have a horizontal rule. `.doc` files hold all their drawings in an equivalent form.

## Settings
**Shapes:** `v:shape` `type`, `v:shapetype` (`o:master`), `v:rect` (LibreOffice adds a `path`, which the schema doesn't allow there; does Word read it?), `v:roundrect` `arcsize` (absent 0.2), `v:oval`, `v:line` `from` `to`, `v:polyline` `points`, `v:curve` `from` `control1` `control2` `to`, `v:arc` `startangle` (0) `endangle` (90), `v:image` `src`, `v:group`, `v:background` `fill` `fillcolor` `o:targetscreensize` (page background, 43).
- Each: `id`, `o:spid`, `o:spt` (built-in kind, 0 to 202: 1 rectangle, 2 rounded, 3 ellipse, 20 line, 75 picture, 136 to 175 WordArt, 202 text box), `class`, `coordsize`, `coordorigin`, `path`, `adj` (up to 8 numbers, some may be empty), `style` (49, 55), `print` (absent = true), `o:connectortype` (none, straight, elbow, curved), `o:bwmode`, `o:bwpure`, `o:bwnormal` (color, auto, grayScale, lightGrayScale, inverseGray, grayOutline, highContrast, black, white, undrawn, blackTextAndLines), `o:clip`, `o:cliptowrap`, `o:preferrelative`, `o:bullet`, `o:userdrawn`, `o:userhidden`, `o:oned`, `o:gfxdata`, `equationxml` (an equation saved for older versions, 66).
- `o:insetmode`: auto, custom. Older diagrams: `o:dgmlayout`, `o:dgmnodekind`, `o:dgmlayoutmru`, `editas` (68).

**Path**, `v:path` `v`, or the shape's `path`: commands m, l, c, x, e, t, r, v, nf, ns, ae, al, at, ar, wa, wr, qx, qy, qb, and Office's editing commands ha to hi; numbers, `@n` and empty values. `limo` (stretch point), `textboxrect`, `fillok`, `strokeok`, `shadowok`, `arrowok`, `gradientshapeok`, `textpathok`, `insetpenok`, `o:extrusionok`, `o:connecttype`, `o:connectlocs`, `o:connectangles`. `o:clippath` `o:v`.
- `v:formulas` > `v:f` `eqn` (at most 128): val, sum, prod, mid, abs, min, max, if, mod, atan2, sin, cos, cosatan2, sinatan2, sqrt, sumangle, ellipse, tan, with `#n`, `@n`, width, height, xcenter, ycenter, xlimo, ylimo, lineDrawn, pixelLineWidth, pixelWidth, pixelHeight, emuWidth, emuHeight, emuWidth2, emuHeight2. Office's `mod` is the root of the sum of squares; hasFill and hasStroke aren't supported.
- `v:handles` > `v:h` `position` `polar` `map` `invx` `invy` `switch` `xrange` `yrange` `radiusrange`: for editing, yet MS-OI29500 says handles of callouts take part in the shape.
- `o:callout` `on` `type` `gap` `angle` (any, 30, 45, 60, 90, auto) `dropauto` `drop` (top, center, bottom, user) `distance` `lengthspecified` `length` `accentbar` `textborder` `minusx` `minusy`.

**Fill:** `filled` (absent true), `fillcolor` (absent white); `v:fill` `id` `on` `type` (solid, gradient, gradientRadial, tile, pattern, frame), `o:fill` `type` (gradientCenter, solid, pattern, tile, frame, gradientUnscaled, gradientRadial, gradient, background), `color`, `opacity`, `color2`, `o:opacity2`, `colors` (stops), `angle`, `focus` (−100 to 100%), `focussize`, `focusposition`, `method` (none, linear, sigma, any, linear sigma), `rotate`, `recolor`; picture `r:id`, `src`, `size`, `origin`, `position`, `aspect` (ignore, atMost, atLeast), `alignshape`.
- Colours: `#rgb`, `#rrggbb`, `rgb()`, names (the 16 of HTML and Word's system names), a number in `[ ]` for old palettes, `fill`, `line`, `this`, and `darken(n)`, `lighten(n)`, `add`, `subtract`, `reverseSubtract`, `blackWhite`, `invert`.

**Line:** `stroked` (true), `strokecolor` (black), `strokeweight` (0.75 pt in Office, 1 pt in the standard), `insetpen`, `o:forcedash`; `v:stroke` `id` `on` `weight` `color` `color2` `opacity` `linestyle` (single, thinThin, thinThick, thickThin, thickBetweenThin) `miterlimit` `joinstyle` (round, bevel, miter) `endcap` (flat, square, round) `dashstyle` (solid, shortdash, shortdot, shortdashdot, shortdashdotdot, dot, dash, longdash, dashdot, longdashdot, longdashdotdot, or numbers) `filltype` (solid, tile, pattern, frame) `src` `r:id` `imageaspect` `imagesize` `imagealignshape`; `startarrow`, `endarrow` (none, block, classic, oval, diamond, open), `startarrowwidth`, `endarrowwidth` (narrow, medium, wide), `startarrowlength`, `endarrowlength` (short, medium, long).
- Single sides: `o:left`, `o:top`, `o:right`, `o:bottom`, `o:column`, with the same settings; drawn only if `on`, and the path is closed with x.

**Shadow:** `v:shadow` `id` `on` `type` (single, double, emboss, perspective, shapeRelative, drawingRelative) `obscured` `color` (808080) `color2` `opacity` `offset` (2pt,2pt) `offset2` `origin` `matrix`. Word for Mac adds a blur, `mv:blur` (such as `40000f`, 2 in our files), which isn't in Microsoft's papers.

**3-D:** `o:extrusion` `on` `type` (perspective, parallel) `render` (solid, wireFrame, boundingCube) `viewpointorigin` `viewpoint` `plane` (XY, ZX, YZ) `skewangle` `skewamt` `foredepth` (0 to 600 pt) `backdepth` (0 to 9600 pt) `orientation` `orientationangle` `lockrotationcenter` `autorotationcenter` `rotationcenter` `rotationangle` `color` `colormode` (auto, custom) `shininess` `specularity` `diffusity` `metal` `edge` `facet` `lightface` `brightness` `lightposition` `lightlevel` `lightharsh` `lightposition2` `lightlevel2` `lightharsh2`; `o:skew` `id` `on` `offset` `origin` `matrix`. `colormode` and `plane` are in the standard, not in our item list. Every element's `v:ext`: view, edit, backwardCompatible.

**Old WordArt:** `v:textpath` `id` `on` `string` `fitshape` `fitpath` `trim` `xscale` `style`: `font`, `font-family`, `font-size`, `font-style`, `font-variant`, `font-weight`, `mso-text-shadow`, `text-decoration`, `v-rotate-letters`, `v-same-letter-heights`, `v-text-align` (left, right, center, justify, letter-justify, stretch-justify; absent = center), `v-text-kern`, `v-text-reverse`, `v-text-spacing-mode` (tightening, tracking), `v-text-spacing`. Shape types 24 to 31 and 136 to 175.

**New WordArt:** `a:prstTxWarp` `prst` with `a:avLst` > `a:gd` `name` `fmla`, in `wps:bodyPr` (also `a:bodyPr` in charts and SmartArt); `fromWordArt`. Kinds: textNoShape, textPlain, textStop, textTriangle, textTriangleInverted, textChevron, textChevronInverted, textRingInside, textRingOutside, textArchUp, textArchDown, textCircle, textButton, textArchUpPour, textArchDownPour, textCirclePour, textButtonPour, textCurveUp, textCurveDown, textCanUp, textCanDown, textWave1, textWave2, textDoubleWave1, textWave4, textInflate, textDeflate, textInflateBottom, textDeflateBottom, textInflateTop, textDeflateTop, textDeflateInflate, textDeflateInflateDeflate, textFadeRight, textFadeLeft, textFadeUp, textFadeDown, textSlantUp, textSlantDown, textCascadeUp, textCascadeDown.

**Horizontal rule:** `o:hr`, `o:hrstd`, `o:hrnoshade`, `o:hrpct` (tenths of a percent), `o:hralign` (left, right, center), with size and colour of the rectangle, or a picture.

**Pictures and borders** (details in 51 and 48): `v:imagedata` and `v:image` `r:id` `r:href` `o:relid` `cropleft` `croptop` `cropright` `cropbottom` `gain` `blacklevel` `gamma` `grayscale` `bilevel` `chromakey` `embosscolor` `recolortarget`; `o:bordertopcolor`, `o:borderleftcolor`, `o:borderbottomcolor`, `o:borderrightcolor` with `w10:bordertop`, `w10:borderleft`, `w10:borderbottom`, `w10:borderright` (`w10:CT_Border/`; none, single, thick, double, hairline, dot, dash, dotDash, dashDotDot, triple, thinThickSmall, thickThinSmall, thickBetweenThinSmall, thinThick, thickThin, thickBetweenThin, thinThickLarge, thickThinLarge, thickBetweenThinLarge, wave, doubleWave, dashedSmall, dashDotStroked, threeDEmboss, threeDEngrave, HTMLOutset, HTMLInset). Fills and lines may name a linked picture by `o:href`, `o:althref`, `o:title`; Office reads them but doesn't keep the last two.

**Text and wrapping** (55, 50): `v:textbox` `inset`; `wrapcoords`; `w10:wrap` `type` (topAndBottom, square, none, tight, through) `side` (both, left, right, largest) `anchorx` (margin, page, text) `anchory` (margin, page, text). **Objects** (69): `o:ole`, `o:oleicon`, `o:LockedField`.

**Diagrams and drawn tables of Word 2002 and 2003:** `v:group` `editas` (canvas, orgchart, radial, cycle, stacked, venn, bullseye) `o:tableproperties` `o:tablelimits`; `o:diagram` `dgmstyle` `autoformat` `reverse` `autolayout` `dgmscalex` `dgmscaley` (65536 = 1:1) `dgmfontsize` `constrainbounds` `dgmbasetextscale`; `o:relationtable` > `o:rel` `idsrc` `iddest` `idcntr`; rules for connected shapes `o:rules` > `o:r` `id` `type` (arc, callout, connector) `how` (top, middle, bottom, left, center, right) `idref` > `o:proxy` `start` `end` `idref` `connectloc`. Connection points `o:connecttype`: none, rect, segments, custom. The shapes are saved too: does Word lay them out again?

**Other holders:** `w:movie` (a link in old files), `com14:compatSp` and `comp:legacyDrawing` (link a DrawingML object to its VML twin). Page size for backgrounds, `o:targetscreensize`: 544,376, 640,480, 720,512, 800,600, 1024,768, 1152,862.
- Locks, `o:lock` `aspectratio` (49), `text`, `shapetype`: written on WordArt and shape types.

**Document defaults:** `w:shapeDefaults` and `w:hdrShapeDefaults` (`w:CT_ShapeDefaults/`) hold `o:shapedefaults` `spidmax` `style` `fill` `fillcolor` `stroke` `strokecolor` `o:allowincell` `o:allowoverlap` `o:insetmode`; `o:shapelayout`; `o:colormru`, `o:colormenu` are menus only.

**Watermark:** an ordinary VML (or DrawingML) object behind the text in each header, known by its name: `PowerPlusWaterMarkObject` (text, silver, `opacity=".5"`, turned 315°) or `WordPictureWatermark` (`gain="19661f"`, `blacklevel="22938f"` for washout).

## Not in the file
- Shape definitions for an `o:spt` without `v:shapetype`; whether Word trusts its own or the file's `path`.
- Integer arithmetic of formulas; angles; arcs to curves; stretching by `limo`.
- Warping: outline of letters from which font size, how curves are bent and split, where the baseline lies, spacing, kerning, spaces at the ends, several lines.
- WordArt in the PDF: outlines, never letters? Searchable text?
- Whether Word converts VML to DrawingML when opening, and what gets lost.
- Shadow, `emboss`, second shadow, 3-D: drawn as vectors or pixels.
- Sizes of half-tone dashes, arrowheads: same as DrawingML?
- Font replacement and "auto" size (`font-size:1pt`) in watermarks.

## Where it can be set
On the shape, shape type, document defaults; `w:pict` in runs, headers, `w:numPicBullet`; `w:background`. Design > Watermark (text, ten suggestions such as CONFIDENTIAL and DRAFT, language, font, size Auto or 36 to 144, colour, semitransparent, diagonal or horizontal; picture, scale Auto, 50, 100, 150, 200 or 500%, washout). Text Effects > Transform.

## Works together with
- Fonts and font replacement (4, 5), right-to-left and East Asian text (63, 64) in WordArt.
- Headers (41): first and even pages without a watermark. Order of layers (49), page colour (43), cell shading over watermarks.
- Shadow and transparency in the PDF (54); pictures washed out (51); picture compression (52).
- Modes (2): in mode 15 text effects and old WordArt coexist. `mc:AlternateContent` (53).
- Rules: paragraph indents, cells, columns, line spacing.
- 48 old pictures and rules in the line. 50 the old form's own wrap settings and outline. 22 shading hides the watermark; borders and indents beside a rule. Also 13, 55, 56, 58, 66, 67, 69, 70, 72, 73, 74, as their entries say.

## Extremes
- Every old WordArt kind with 1 letter, a long line, several lines, empty `string`, letters without outline (bitmap fonts, emoji), a missing font.
- Handles at the ends of their range; every new warp at extreme `adj`; box 1 pt high; huge and tiny fonts.
- Watermark longer than the page, landscape pages, one per section, in a table in the header.
- Path with `@n` before its formula, missing numbers, `limo` stretch, hundreds of commands.
- Shape type used before it's defined, missing, defined twice with the same `id`; `coordsize` 0 or negative.
- `filled` and `v:fill on` in conflict; `strokeweight` and `weight`; units missing.
- `v:ext="edit"` attributes that describe editing only.
- Rules of 0%, 100%, over 100%, with height 0, 1.5 pt, 100 pt, in a cell, centred with indents.
- `print="f"`; `visibility:hidden`.

## Questions for step 2
1. Does Word draw VML by its own path, or convert it to DrawingML first? Does a drawing print the same in both forms?
2. How are VML formulas, paths, arcs, `limo`, `o:clippath` and `o:cliptowrap` computed and rounded?
3. What does each built-in `o:spt` look like without a shape type, and with one that differs?
4. Which fills are drawn for every `type`, `method`, `focus`, `angle`, `focusposition` and colour function?
5. Which lines for every dash, style, join, cap, arrowhead, `insetpen`, and for single sides?
6. What do each shadow `type`, `offset`, `matrix`, `origin` and `opacity` print?
7. Which parts of `o:extrusion` and `o:skew` does Word still print, and how?
8. How is text laid along the path for each old WordArt kind: size, spacing, alignment, kerning?
9. How does each `prst` warp bend letters, for one and more lines and every handle value?
10. Does warped text stay text in the PDF? With which outlines and line widths?
11. How does `font-size:1pt` or a missing size choose the size of a watermark?
12. Which pages and sections show the watermark, over what, and how is half transparency written?
13. How wide, high, and where is a rule for each `o:hr*` setting; what line height does it take, and which colours does its shaded form use?
14. What do `v:background` and `print` do on paper? For `o:bwmode` and `o:bwpure` see [72](72-colours.md), question 9.
15. Which value wins when they disagree: `filled`, `fillcolor`, `stroked`, `strokecolor`, `strokeweight`, `path` on the shape or those of `v:fill`, `v:stroke`, `v:path`; `style` or `w10:wrap` `anchorx` `anchory`?
16. Does `o:callout` change a callout's shape on opening?
17. When are `o:shapedefaults` used for shapes in the file?
18. Does `o:diagram`, `o:rules` or `o:tableproperties` change the saved shapes?
19. What do turned, mirrored and grouped WordArt look like?
20. What do `fitpath`, `fitshape`, `trim`, `xscale`, reversed, turned and same-height letters change in old WordArt?
21. Which twin is printed when `o:spid`, `com14:compatSp` or `comp:legacyDrawing` tie two copies together, and what do two shapes with one `o:spid` give?
22. Do `o:lock` `text` and `shapetype` change how WordArt is drawn?
23. Do underline, strikethrough, highlight and shading follow the bend of warped text?
