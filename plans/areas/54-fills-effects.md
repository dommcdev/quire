# 54. Fills, transparency, effects
Plain, gradient, pattern, picture fills; transparency; shadow, glow, reflection, soft edge, blur; 3-D. For shapes, lines, pictures, charts, SmartArt and drawing text. Colours and every change made to them are [72](72-colours.md); the theme is [25](25-styles-and-themes.md); text effects in `w14:` are area 13; recolouring pictures is [51](51-crop-rotate-recolour.md).

## Settings
**Fills**
- `a:noFill`; `a:solidFill`; `a:grpFill` (the group's); none at all (then the style's).
- `a:gradFill` `flip` (none, x, y, xy), `rotWithShape`: `a:gsLst` > `a:gs` `pos` (two or more, any order, same position twice); `a:lin` `ang` `scaled`; `a:path` `path` (shape, circle, rect) with `a:fillToRect` `l` `t` `r` `b`; `a:tileRect`. Neither `a:lin` nor `a:path`.
- `a:pattFill` `prst`, `a:fgClr`, `a:bgClr`: pct5, pct10, pct20, pct25, pct30, pct40, pct50, pct60, pct70, pct75, pct80, pct90, horz, vert, ltHorz, ltVert, dkHorz, dkVert, narHorz, narVert, dashHorz, dashVert, cross, dnDiag, upDiag, ltDnDiag, ltUpDiag, dkDnDiag, dkUpDiag, wdDnDiag, wdUpDiag, dashDnDiag, dashUpDiag, diagCross, smCheck, lgCheck, smGrid, lgGrid, dotGrid, smConfetti, lgConfetti, horzBrick, diagBrick, solidDmnd, openDmnd, dotDmnd, plaid, sphere, weave, divot, shingle, wave, trellis, zigZag.
- `a:blipFill` `dpi` `rotWithShape`: `a:stretch` with `a:fillRect`, or `a:tile` `tx` `ty` `sx` `sy` `flip` `algn` (tl, t, tr, l, ctr, r, bl, b, br); `a:srcRect` and transparency (51).

**Effects**, `a:effectLst` (each at most once)
- `a:outerShdw` `blurRad` `dist` `dir` `sx` `sy` `kx` `ky` `algn` (absent = b) `rotWithShape` (absent = true). `a:innerShdw` `blurRad` `dist` `dir`. `a:prstShdw` `prst` `dist` `dir`: shdw1, shdw2, shdw3, shdw4, shdw5, shdw6, shdw7, shdw8, shdw9, shdw10, shdw11, shdw12, shdw13, shdw14, shdw15, shdw16, shdw17, shdw18, shdw19, shdw20. Negative values?
- `a:glow` `rad`. `a:softEdge` `rad`. `a:blur` `rad` `grow`. `a:fillOverlay` `blend`: over, mult, screen, darken, lighten.
- `a:reflection` `blurRad` `stA` `stPos` `endA` `endPos` `dist` `dir` `fadeDir` `sx` `sy` `kx` `ky` `algn` `rotWithShape`.
- `a:effectDag`, `a:cont` (`a:CT_EffectContainer/`) `type` (sib, tree) `name`, with `a:effect` `ref`, `a:alphaModFix` `amt`, `a:alphaOutset` `rad`, `a:blend`, `a:fill`, `a:relOff` `tx` `ty`, `a:xfrm` `sx` `sy` `kx` `ky` `tx` `ty`. Does Word draw any of it?
- `a14:shadowObscured` `val`: shadow hidden behind the shape.

**3-D**
- `a:scene3d`: `a:camera` `prst` `fov` (0 to 180°) `zoom` (absent = 100%), `a:rot` `lat` `lon` `rev`; `a:lightRig` `rig` `dir`; `a:backdrop` with `a:anchor` `x` `y` `z`, `a:norm` and `a:up` `dx` `dy` `dz`.
  - Cameras: legacyObliqueTopLeft, legacyObliqueTop, legacyObliqueTopRight, legacyObliqueLeft, legacyObliqueFront, legacyObliqueRight, legacyObliqueBottomLeft, legacyObliqueBottom, legacyObliqueBottomRight, legacyPerspectiveTopLeft, legacyPerspectiveTop, legacyPerspectiveTopRight, legacyPerspectiveLeft, legacyPerspectiveFront, legacyPerspectiveRight, legacyPerspectiveBottomLeft, legacyPerspectiveBottom, legacyPerspectiveBottomRight, orthographicFront, isometricTopUp, isometricTopDown, isometricBottomUp, isometricBottomDown, isometricLeftUp, isometricLeftDown, isometricRightUp, isometricRightDown, isometricOffAxis1Left, isometricOffAxis1Right, isometricOffAxis1Top, isometricOffAxis2Left, isometricOffAxis2Right, isometricOffAxis2Top, isometricOffAxis3Left, isometricOffAxis3Right, isometricOffAxis3Bottom, isometricOffAxis4Left, isometricOffAxis4Right, isometricOffAxis4Bottom, obliqueTopLeft, obliqueTop, obliqueTopRight, obliqueLeft, obliqueRight, obliqueBottomLeft, obliqueBottom, obliqueBottomRight, perspectiveFront, perspectiveLeft, perspectiveRight, perspectiveAbove, perspectiveBelow, perspectiveAboveLeftFacing, perspectiveAboveRightFacing, perspectiveContrastingLeftFacing, perspectiveContrastingRightFacing, perspectiveHeroicLeftFacing, perspectiveHeroicRightFacing, perspectiveHeroicExtremeLeftFacing, perspectiveHeroicExtremeRightFacing, perspectiveRelaxed, perspectiveRelaxedModerately.
  - Lights: legacyFlat1, legacyFlat2, legacyFlat3, legacyFlat4, legacyNormal1, legacyNormal2, legacyNormal3, legacyNormal4, legacyHarsh1, legacyHarsh2, legacyHarsh3, legacyHarsh4, threePt, balanced, soft, harsh, flood, contrasting, morning, sunrise, sunset, chilly, freezing, flat, twoPt, glow, brightRoom; from tl, t, tr, l, r, bl, b, br.
- `a:sp3d` `z` `extrusionH` `contourW` `prstMaterial` (absent = warmMatte): `a:bevelT`, `a:bevelB` (`a:bevel` in tables) `w` `h` (absent = 76200) `prst` (absent = circle); `a:extrusionClr`, `a:contourClr`. Bevels: relaxedInset, circle, slope, cross, angle, softRound, convex, coolSlant, divot, riblet, hardEdge, artDeco. Materials: legacyMatte, legacyPlastic, legacyMetal, legacyWireframe, matte, plastic, metal, warmMatte, translucentPowder, powder, dkEdge, softEdge, clear, flat, softmetal.
- Text: `a:flatTx` `z` keeps text flat.

**Theme and style:** `a:fmtScheme` `name` with `a:fillStyleLst`, `a:effectStyleLst` (`a:effectStyle`), `a:bgFillStyleLst`; `a:style` or `wps:style` with `a:fillRef` and `a:effectRef` `idx` (0 none, 1 to 3, 1001 to 1003 for backgrounds) and a colour that replaces `phClr`. Underlines of drawing text: `a:uFill`, `a:uFillTx`.
**Switched off:** `a14:hiddenFill`, `a14:hiddenLine` (`w`, `cap`, `cmpd`, `algn`), `a14:hiddenEffects`, `a14:hiddenScene3d`, `a14:hiddenSp3d` (`z`, `extrusionH`, `contourW`, `prstMaterial`): what the shape had before "none" was chosen.

## Not in the file
- Gradients: interpolation in which colour space, gamma; number of steps; drawn as a PDF shading, as strips or as pixels; angle in non-square shapes; transparency along it.
- Patterns: the 8 × 8 dots, their size on paper, where they start, drawn as pixels or as a PDF pattern.
- Tiles: starting point, size from resolution, seams.
- Effects: blur kernel, pixel resolution, margins, edge rounding, colour and alpha; when Word turns the shape or the page area into a picture.
- Drawing order of effects, fill, line, text; does the shadow cover the inside of a shape without fill; shadow of text in a box without fill.
- 3-D: projection, light, materials, smoothing, resolution.
- Transparency in PDF/A, or for printers without it: flattening.

## Where it can be set
Directly on shape, line, picture, group; shape style; theme; chart style (67); SmartArt colours and styles (68); page background (43); VML (57). Word's Format Shape pane: Fill (none, solid, gradient with presets, type, direction, angle, stops, position, transparency, brightness, rotate with shape; picture or texture with transparency, tile offsets, scale, alignment, mirror, rotate with shape; one of 48 patterns), Shadow (presets, colour, transparency, size, blur, angle, distance), Reflection (transparency, size, blur, distance), Glow (colour, size, transparency), Soft Edges (size), 3-D Format (top and bottom bevel, depth, contour, material, lighting and its angle), 3-D Rotation (X, Y, Z, perspective, keep text flat, distance from ground).

## Works together with
- Crop shapes and picture changes (51); shrinking and compression (52) of the pixels effects are made of.
- Groups (56): fill across the group, effects once for the whole. Turned shapes: `rotWithShape`, light direction.
- Text (55): shadow or 3-D moves to text when there is no fill and line. WordArt (57).
- Lines (53): gradients along lines; dash and arrowheads under shadows; path `lighten`, `darken`.
- Size and place (49): is the frame enlarged? Wrapping (50). Objects cut at cells or page.
- High dpi, page size, and everything below that shows through.
- 41 half-transparent watermarks in headers. Also 13, 43, 48, 67, 68, 69, 70, 72, 73, 74, as their entries say.

## Extremes
- Alpha 0%, 50%, 100% on fill, line, stops, shadow; many layers.
- Gradient with 2 to 10 or more stops, all at one place, none at 0 or 100%; angles 0, 45, 90, 359.99°; `a:fillToRect` outside 0 to 100%; `tileRect` negative.
- Blur, distance, radius 0, 1 EMU, 100 pt, larger than the shape or page; scale 0%, 100%, 200%, negative; skew ±89°.
- Lines and pictures without area; empty text; free forms with holes; shape of 1 pt and of a whole page.
- Every effect together; group effect and child effect; effect on inline object, in a cell, at the page edge, in the header behind text.
- 3-D with turning only, no depth; text in it; fov 0 and 180°; parts of a turned group at different `z`; a bevel wider than half the shape; `a:backdrop`.
- Modes 15 to 11; DrawingML against VML fallback, which has fewer effects.

## Questions for step 2
1. → [72](72-colours.md), question 1.
2. → [72](72-colours.md), question 2.
3. → [72](72-colours.md), question 4.
4. How is a linear gradient drawn: ends, angle with `scaled` on and off, stops, number of steps, colour space, and in turned and mirrored shapes with each `rotWithShape`?
5. And `circle`, `rect` and `shape` gradients, with each `a:fillToRect`, `a:tileRect`, `flip` and `rotWithShape`?
6. What is the picture, size, origin and resolution of every pattern?
7. Where do tiles start and how large are they, for each alignment, mirror, offset, scale and resolution?
8. How is transparency written for fills, lines, gradients, patterns and pictures? Does the fill show through the inner half of a half-transparent line?
9. What exactly is drawn for an outer shadow: shape, offset, blur, resolution, colour, clip under the shape?
10. The same for inner shadow and each `a:prstShdw`?
11. When does an effect turn vectors or text into pixels, at which resolution, and which area?
12. In which order do several effects act, and what do they do on shapes without fill or line?
13. What does Word draw of `a:effectDag`?
14. How do camera and projection place a flat shape, and is there a case that stays vector?
15. What do turned cameras do to a flat shape and its text without depth?
16. Which effect lands on text, and when?
17. How do theme fills and effects work with `phClr`, and which `idx` values are allowed?
18. How does a fill run across a group with `a:grpFill`?
19. Does the shadow show through a shape without fill or with a half-transparent one, for `a14:shadowObscured` on, off and absent?
20. Does export to PDF/A or printing change any of this?
21. What is drawn for glow, soft edge and blur, with which falloff?
22. What is drawn for a reflection, and for `a:fillOverlay`?
23. Which colours do front, bevel and sides of a shape get, for each light, direction and material?
24. How do bevel, contour and depth look, for each kind and size?
25. Does a switched-off line, fill or effect still take room, move text or wrapping, or show in older modes?
