# 51. Crop, rotate, recolour
What Word does to a picture before drawing it: cutting, stretching, turning, mirroring, cutting to a shape, and every colour and artistic change. Reading and compressing the pixels is [52](52-picture-formats.md); outline, shadow and other effects around it are [53](53-shapes-lines-arrows.md) and [54](54-fills-effects.md).

Documents: crop 6%, rotated 2%, recoloured 1%.

## Settings
**Crop**
- `a:srcRect` `l` `t` `r` `b`: thousandths of a percent (also written "25%"), absent = 0. Negative adds empty room, but only if the picture isn't tiled (MS-OI29500). Above 100%, or left and right together 100% or more: undefined.
- `a:stretch` > `a:fillRect` `l` `t` `r` `b`: where in the frame the picture lies, may be negative. `a:stretch` empty or absent, or `a:tile` in a picture (54).
- Crop to shape: `a:prstGeom` or `a:custGeom` in `pic:spPr` (53). "Fill" and "Fit" save as crops.
- `pic:blipFill` (`a:blipFill` in shapes) `rotWithShape`, `dpi` (52).
- VML, `v:imagedata` (and `v:image`): `cropleft`, `croptop`, `cropright`, `cropbottom`: fractions, or 65536ths with "f". `o:cliptowrap`, `o:clippath` in 57.

**Turn and mirror**
- `a:xfrm` `rot`: clockwise, 60000ths of a degree, any signed 32-bit number, absent = 0. `flipH`, `flipV`. VML: `rotation`, `flip` in `style` (57).
- 3-D turning with `a:scene3d` (54).

**Recolour**, in any order inside `a:blip`; each changes the result of the one before
- `a:lum` `bright`, `contrast`: −100% to 100%, absent 0. `a:grayscl`. `a:biLevel` `thresh`: 0 to 100%.
- `a:duotone` with two colours (interpolated by the pixel's luminance). Word's "Recolor" gallery: Automatic, Grayscale, Sepia, Washout, Black and White 25, 50, 75%, and dark and light variants of text and accent colours.
- `a:clrChange` `useA` (absent = true) with `a:clrFrom`, `a:clrTo`: "Set Transparent Color". `a:clrRepl`.
- `a:alphaModFix` `amt` (absent = 100%): picture transparency. `a:alphaBiLevel` `thresh`, `a:alphaCeiling`, `a:alphaFloor`, `a:alphaInv`, `a:alphaMod`, `a:alphaRepl` `a`.
- `a:hsl` `hue` `sat` `lum`; `a:tint` `hue` `amt`; `a:blur` `rad` `grow` (absent = true); `a:fillOverlay` `blend` (over, mult, screen, darken, lighten).
- VML, `v:imagedata`: `gain` (contrast, absent 1), `blacklevel` (brightness, −0.5 to 0.5), `gamma` (absent 1), `grayscale`, `bilevel`, `chromakey`, `embosscolor`, `recolortarget`; `o:relid` and `r:pict` are not read or kept by Word. Also `id`.

**Corrections and artistic effects** (`a14:imgProps` > `a14:imgLayer` `r:embed` > `a14:imgEffect` `visible`, absent = true). The saved `a:blip` already holds the result; `imgLayer` points to the original as HD Photo (`.wdp`).
- `a14:sharpenSoften` `amount` (−100% to 100%), `a14:brightnessContrast` `bright` `contrast` (−100% to 100%), `a14:colorTemperature` `colorTemp` (1500 to 11500 K, absent 6500), `a14:saturation` `sat` (0 to 400%).
- `a14:backgroundRemoval` `t` `b` `l` `r` with `a14:foregroundMark` and `a14:backgroundMark` `x1` `y1` `x2` `y2`.
- 22 artistic effects, each but blur with `trans` (0 to 100%): `a14:artisticBlur` `radius` (0–100, absent 10); `artisticCement` `crackSpacing` (0–100); `artisticChalkSketch` `pressure` (0–4); `artisticCrisscrossEtching` `pressure` (0–100); `artisticCutout` `numberOfShades` (0–6); `artisticFilmGrain` `grainSize` (0–100); `artisticGlass` `scaling` (0–100); `artisticGlowDiffused` `intensity` (0–10); `artisticGlowEdges` `smoothness` (0–10); `artisticLightScreen` `gridSize` (0–10, absent 4); `artisticLineDrawing` `pencilSize` (0–100); `artisticMarker` `size` (0–100); `artisticMosiaicBubbles` `pressure` (0–100); `artisticPaintBrush` `brushSize` (0–10); `artisticPaintStrokes` `intensity` (0–10); `artisticPastelsSmooth` `scaling` (0–100); `artisticPencilGrayscale` `pencilSize` (0–100); `artisticPencilSketch` `pressure` (0–100); `artisticPhotocopy` `detail` (0–10); `artisticPlasticWrap` `smoothness` (0–10); `artisticTexturizer` `scaling` (0–100); `artisticWatercolorSponge` `brushSize` (0–10).

**Black and white**, `bwMode` on `pic:spPr` and `a:spPr`: clr, auto, gray, ltGray, invGray, grayWhite, blackGray, blackWhite, black, white, hidden. Meant for printers without colour.

**Style**, `pic14:style`: a picture's line, fill and effect references to the theme.

## Not in the file
- Rounding: crop to whole pixels, frame to dots, the corners of a turned picture, arithmetic of every colour change (fixed point, order, premultiplied transparency).
- The order of crop, shrink, recolour, compress; whether cropped-off pixels stay in the PDF.
- What happens to a metafile: crops cut it, `a:lum`, `a:duotone` and the rest change pens and brushes, or turn it into a picture.
- Turned pictures: drawn with a turned matrix or as new pixels; smoothing at the edges and of masks.
- The box of a turned picture and which quarter it counts as lying on its side.
- Which changes turn a palette or JPEG picture into something else.

## Where it can be set
Directly on the picture; picture styles of the gallery (saved as direct settings); through theme colours in `a:duotone`; on the group around it (turn, flip); picture fills of shapes, charts, SmartArt and bullets use the same `a:blip` changes. Field switches of `INCLUDEPICTURE` don't change colours.
Word's Format Picture pane: Sharpness, Brightness, Contrast, Saturation, Temperature, recolour presets, Transparency, Artistic Effects, Crop (size and offset of picture and of crop). Compress Pictures > "Delete cropped areas of pictures" throws the hidden part away when saving.

## Works together with
- 48 and 49: room and place of a turned or cropped picture. 50: outline for tight wrapping.
- 52: shrinking depends on the size and the crop. Two uses of one file with different crops.
- 53 and 54: outline follows the crop shape; shadow of a transparent picture; 3-D turning; soft edges.
- 56: turns and flips of groups add up, odd scales. 57: VML of the same picture. 69: preview of an embedded object.
- Theme (25) for duotone; page background (43) seen through transparency.
- Also 67, 68, 70, as their entries say.

## Extremes
- Crops of 0, 1 thousandth, under a pixel, 99.999%, 100%, over 100%, negative, mixed signs, one side only; of a picture 1 pixel wide.
- Turns of 0, 1/60000°, 45°, 89.99°, 90°, 135°, 180°, 270°, 360°, negative, several rounds; together with flips, crops and unequal scaling.
- Every recolouring of: a grey, palette, 1-bit, CMYK, transparent, 16-bit, animated, vector picture. Two or more at once, the same twice, in different orders.
- Brightness and contrast at −100, 0, 100%; threshold 0 and 100%; transparency 0, 100% and above.
- An unknown or empty `a:blip` child; `a14:imgEffect` whose `visible` is false while the saved picture shows it; missing `.wdp`.
- Crop to shapes with several paths, open paths, or none; with an outline and arrow heads.
- The DrawingML picture against its VML fallback; modes 15, 14, 12, 11.

## Questions for step 2
1. How do crop, `a:fillRect` and frame size give the drawn rectangle and the kept pixels, in DrawingML, VML and `.doc`?
2. What is drawn for crops of 100% or more, and with tiling?
3. How is a turned picture placed and how do its corners round? Which mode rounds which box?
4. In which order do flip, turn, crop and group changes act?
5. What is the exact arithmetic of `a:lum`, `a:grayscl`, `a:biLevel` and `a:duotone`?
6. Does the order of children of `a:blip` matter?
7. What do `gain`, `blacklevel`, `gamma`, `chromakey`, `grayscale`, `bilevel`, `embosscolor` and `recolortarget` do in Word?
8. Does Word ever work out an artistic effect again, or is the saved picture always what prints? Also when `visible` is false?
9. How does each change treat metafiles and SVG?
10. What does `a:clrChange` match: exact colour, a tolerance, before or after shrinking and compression?
11. Does `bwMode` ever matter on paper, or in a printer's greyscale setting?
12. Does `pic14:style` draw an outline or effect when `pic:spPr` has none?
13. How is a picture cut to a shape: by a clip path or a mask? What about its fill (`a:solidFill`) behind transparent parts?
14. Which changes stop Word from keeping palettes, 1-bit or JPEG data?
15. What do `a:tint`, `a:hsl`, `a:blur` and `a:fillOverlay` do inside `a:blip`, if anything?
16. The same for `a:clrChange`, `a:clrRepl`, `a:alphaModFix` and the other `a:alpha…` changes?
17. What do two changes give together, in both orders in the file (`a:lum` with `a:grayscl` or `a:duotone`, `a:clrChange` with `a:alphaModFix`, `a:grayscl` with `a:biLevel`), and is each result rounded to 8 bits?
