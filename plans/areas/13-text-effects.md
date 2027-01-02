# 13. Text effects: shadow, outline, glow, fills
Old effects of the Font dialog and the newer ones of Text Effects. Effects of shapes and WordArt are 54 and 57.

## Settings
**Old** (2% of documents use any effect): `w:outline`, `w:shadow`, `w:emboss`, `w:imprint`, toggles. Microsoft: `w:emboss` and `w:imprint` exclude the others. **Animation** `w:effect`: `blinkBackground`, `lights`, `antsBlack`, `antsRed`, `shimmer`, `sparkle`, `none`. Today's dialog has none of these animations.

**Since Word 2010:**
- **Fill** `w14:textFill`: `w14:noFill`, `w14:solidFill`, `w14:gradFill` with `w14:gsLst`, `w14:gs` (`w14:pos` 0 to 100000) and `w14:lin` (`w14:ang` 0 to 21600000, `w14:scaled`) or `w14:path` (`shape`, `circle`, `rect`) with `w14:fillToRect` (`w14:l`, `w14:t`, `w14:r`, `w14:b`).
- **Outline** `w14:textOutline`: width `w14:w` EMU 0 to 20116800; `w14:cap` `rnd`, `sq`, `flat`; `w14:cmpd` `sng`, `dbl`, `thickThin`, `thinThick`, `tri`; `w14:algn` `ctr`, `in`; a fill; `w14:prstDash` `solid`, `dot`, `sysDot`, `dash`, `sysDash`, `lgDash`, `dashDot`, `sysDashDot`, `lgDashDot`, `lgDashDotDot`, `sysDashDotDot`; joins `w14:round`, `w14:bevel`, `w14:miter` (`w14:lim`).
- **Shadow** `w14:shadow`: `w14:blurRad`, `w14:dist`, `w14:dir`, `w14:sx`, `w14:sy`, `w14:kx`, `w14:ky`, `w14:algn` `none`, `tl`, `t`, `tr`, `l`, `ctr`, `r`, `bl`, `b`, `br`, a colour.
- **Glow** `w14:glow`: `w14:rad`, a colour.
- **Reflection** `w14:reflection`: as the shadow but without a colour, and `w14:stA`, `w14:stPos`, `w14:endA`, `w14:endPos`, `w14:fadeDir`.
- **3-D** `w14:props3d`: `w14:extrusionH`, `w14:contourW`, `w14:prstMaterial` `legacyMatte`, `legacyPlastic`, `legacyMetal`, `legacyWireframe`, `matte`, `plastic`, `metal`, `warmMatte`, `translucentPowder`, `powder`, `dkEdge`, `softEdge`, `clear`, `flat`, `softmetal`, `none`; `w14:bevelT`, `w14:bevelB` with `w14:w`, `w14:h`, `w14:prst` `relaxedInset`, `circle`, `slope`, `cross`, `angle`, `softRound`, `convex`, `coolSlant`, `divot`, `riblet`, `hardEdge`, `artDeco`; `w14:extrusionClr`, `w14:contourClr`.
- **Scene** `w14:scene3d`: `w14:camera` `w14:prst`: `legacyObliqueTopLeft`, `legacyObliqueTop`, `legacyObliqueTopRight`, `legacyObliqueLeft`, `legacyObliqueFront`, `legacyObliqueRight`, `legacyObliqueBottomLeft`, `legacyObliqueBottom`, `legacyObliqueBottomRight`, `legacyPerspectiveTopLeft`, `legacyPerspectiveTop`, `legacyPerspectiveTopRight`, `legacyPerspectiveLeft`, `legacyPerspectiveFront`, `legacyPerspectiveRight`, `legacyPerspectiveBottomLeft`, `legacyPerspectiveBottom`, `legacyPerspectiveBottomRight`, `orthographicFront`, `isometricTopUp`, `isometricTopDown`, `isometricBottomUp`, `isometricBottomDown`, `isometricLeftUp`, `isometricLeftDown`, `isometricRightUp`, `isometricRightDown`, `isometricOffAxis1Left`, `isometricOffAxis1Right`, `isometricOffAxis1Top`, `isometricOffAxis2Left`, `isometricOffAxis2Right`, `isometricOffAxis2Top`, `isometricOffAxis3Left`, `isometricOffAxis3Right`, `isometricOffAxis3Bottom`, `isometricOffAxis4Left`, `isometricOffAxis4Right`, `isometricOffAxis4Bottom`, `obliqueTopLeft`, `obliqueTop`, `obliqueTopRight`, `obliqueLeft`, `obliqueRight`, `obliqueBottomLeft`, `obliqueBottom`, `obliqueBottomRight`, `perspectiveFront`, `perspectiveLeft`, `perspectiveRight`, `perspectiveAbove`, `perspectiveBelow`, `perspectiveAboveLeftFacing`, `perspectiveAboveRightFacing`, `perspectiveContrastingLeftFacing`, `perspectiveContrastingRightFacing`, `perspectiveHeroicLeftFacing`, `perspectiveHeroicRightFacing`, `perspectiveHeroicExtremeLeftFacing`, `perspectiveHeroicExtremeRightFacing`, `perspectiveRelaxed`, `perspectiveRelaxedModerately`; `w14:lightRig` `w14:rig`: `legacyFlat1`, `legacyFlat2`, `legacyFlat3`, `legacyFlat4`, `legacyNormal1`, `legacyNormal2`, `legacyNormal3`, `legacyNormal4`, `legacyHarsh1`, `legacyHarsh2`, `legacyHarsh3`, `legacyHarsh4`, `threePt`, `balanced`, `soft`, `harsh`, `flood`, `contrasting`, `morning`, `sunrise`, `sunset`, `chilly`, `freezing`, `flat`, `twoPt`, `glow`, `brightRoom`, `w14:dir` `tl`, `t`, `tr`, `l`, `r`, `bl`, `b`, `br`; `w14:rot` `w14:lat`, `w14:lon`, `w14:rev`.
- **Colours** `w14:srgbClr`, `w14:schemeClr`: `bg1`, `tx1`, `bg2`, `tx2`, `accent1` to `accent6` (`accent2`, `accent3`, `accent4`, `accent5`, `accent6`), `hlink`, `folHlink`, `dk1`, `lt1`, `dk2`, `lt2`, `phClr`; changed by `w14:tint`, `w14:shade`, `w14:alpha`, `w14:hueMod`, `w14:sat`, `w14:satOff`, `w14:satMod`, `w14:lum`, `w14:lumOff`, `w14:lumMod`.
- Switches are `w14:val` `true`, `false`, `1`, `0`. Extensions in `w14:extLst`.

## Not in the file
- What print and PDF do with each: vector, picture of which resolution, or nothing. Text that becomes a picture may no longer be text.
- Old shadow: a grey copy, moved by part of the size. Old outline: lines of which width. Emboss and imprint: their two extra colours.
- Whether a gradient runs over a letter, word, run, line or paragraph. Effects at line ends.
- Word drops some of these in older modes; `mc:Fallback` isn't used for them.

## Where it can be set
Direct, character and paragraph style, defaults, numbering level. Table styles may hold them too.
Word's Format Text Effects pane: Text Fill (none, solid, gradient), Text Outline (none, solid, gradient; the arrowheads are greyed out), Shadow, Reflection, Glow, Soft Edges, 3-D Format (bevels, depth, contour, material, lighting). It has no 3-D Rotation and no picture or pattern fill. Soft Edges has no element in `w14:`.

## Works together with
Text colour and automatic colour (11): `w14:textFill` against `w:color`. Underline and strikethrough (do they get it?), bold, small sizes, letter spacing, highlight and shading behind (11, 12), fonts in colour, PDF numbers (text with effects is sized another way, 6), mode (2), Arabic joins (64).

54 the same effects on shapes; 57 old WordArt beside text effects.

Also 20, 66, 72, as their entries say.

## Extremes
Every effect at 1, 11 and 400 pt; no fill and no outline; full transparency; blur, glow and distance of 0 and the largest; outlines thicker than the stem; one stop or ten in a gradient; on a space, symbol, bullet, emoji or picture; at the page edge; exact line heights.

## Questions for step 2
1. What does each old effect draw, in which colours, offsets and widths, by size? Together with each other?
2. Is any `w:effect` printed?
3. For each new effect: what does the PDF contain, and where is it a picture, at what resolution?
4. Does any effect change widths, line height or breaks?
5. Over what area does a gradient run, for a run over two lines, and with `w14:scaled`?
6. Do underline, strikethrough, highlight and bullet take the effect?
7. Which of `w14:textFill`, `w:color` and a theme colour wins, and when do they disagree in real files?
8. In which order are shadow, glow, reflection, outline and fill drawn, within a line and between lines?
9. Are 3-D and scene settings drawn at all in the body?
10. Which old and new effects are left out, or drawn another way, in modes 11, 12 and 14?
