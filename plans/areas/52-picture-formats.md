# 52. Picture formats and compression
Which files Word can show, how it reads them, and which pixels, lines and letters end up in the PDF. Used by pictures, picture fills (54), bullets (26), page background (43), charts (67) and object previews (69). Crop and recolour are [51](51-crop-rotate-recolour.md).

Documents: PNG 29%, JPEG 21%, EMF 3.6%, WMF 2.8%, GIF 0.3%, SVG 0.1%.

## Settings
- The file, `a:blip` `r:embed` and `r:link` (`r:link` with "Insert and Link" keeps both); VML `v:imagedata` `r:id`, `r:href`; `v:fill` and `v:stroke` `r:id`.
- Compression at the last saving, `cstate`: email, screen, print, hqprint, none (absent = none). Office doesn't compress at hqprint as the standard says.
- Resolution given to a picture fill, `dpi` on `a:blipFill` and `pic:blipFill`.
- `a14:useLocalDpi` `val`: the picture's own setting beats the document's.
- Document: `w14:defaultImageDpi` (0, 96, 150, 220, 330, 32767), `w:doNotAutoCompressPictures`, `w14:discardImageEditingData` (true, false); web settings `w:pixelsPerInch`.
- SVG: `asvg:svgBlip` `r:embed` `r:link` in the `a:blip` of its PNG stand-in.
- Shown when the picture can't be: alternative text `descr`, `title` (`wp:docPr`, `pic:cNvPr`, `wps:cNvPr`, `wpg:cNvPr`), VML `alt`.
- The content type and file name ending in the package may contradict the data.

## Not in the file
**Formats.** Microsoft lists for Word on Windows: svg, emf, wmf, emz, wmz, jpg, jpeg, jfif, jpe, png, bmp, dib, rle, gif, tif, tiff; one report says the dialog also lists webp, ico and avif; heic is unknown. No longer shown: EPS (since 2017/2018), PICT, pct, pcz (since 2019). Files from a Mac may hold PDF, PICT, JPEG 2000, PSD, TGA, SGI, FlashPix, QuickTime. HD Photo (`.wdp`, JPEG XR) is used for originals, maybe for pictures too. Older filters: CGM, WPG, PCX, CDR.
- **PNG:** colour types 0, 2, 3, 4, 6 with 1, 2, 4, 8, 16 bits; interlaced; `tRNS`, `gAMA`, `cHRM`, `sRGB`, `iCCP`, `cICP`, `sBIT`, `bKGD`, `pHYs` (unit unknown or metre), `eXIf`; animated PNG; broken checksums, cut off files.
- **JPEG:** baseline, extended, progressive, arithmetic, lossless, 12-bit; grey, YCbCr, RGB, CMYK, YCCK, with and without the Adobe marker; 4:4:4, 4:2:2, 4:2:0, 4:1:1; restart markers; JFIF density, unit 0, 1, 2; Exif resolution and orientation 1 to 8; ICC in one or more parts; MPO; cut off files.
- **GIF:** 87a, 89a; 2 to 256 colours, local and global palettes; transparency; interlaced; animated (first frame, offset frames, disposal); pixel aspect.
- **BMP and DIB:** core, info, V4, V5 headers; 1, 4, 8, 16, 24, 32 bits; RLE4, RLE8, bit fields, embedded JPEG or PNG; top-down; alpha; pixels per metre; palette shorter than stated.
- **TIFF:** strips, tiles, planes; 1, 4, 8, 16, 32 bits; white or black is zero, RGB, palette, CMYK, YCbCr, Lab, mask; none, PackBits, CCITT 2, 3, 4, LZW, predictor, Deflate, JPEG old and new; alpha premultiplied or not; fill order; resolution units; orientation 1 to 8; several pages; both byte orders; BigTIFF.
- **WebP:** lossy, lossless, alpha, animated. **HEIC, AVIF:** need codecs in Windows; 10-bit, alpha, orientation. **ICO:** several sizes, PNG inside.
- **JPEG XR:** 8 to 32 bits, alpha.
- **SVG:** the PNG stand-in or the vectors? Units, `viewBox`, `preserveAspectRatio`, CSS, text and missing fonts, gradients, patterns, masks, clip paths, filters, `use`, `symbol`, markers, embedded pictures, opacity, scripts, `currentColor`. Recoloured icons, compressed svgz.
- **EMF.** Header and comments: EMR_HEADER (with extensions 1, 2), EMR_EOF, EMR_COMMENT and its EMF+, EMFSPOOL, BEGINGROUP, ENDGROUP, MULTIFORMATS, WINDOWS_METAFILE, UNICODE_STRING, UNICODE_END. Lines and areas: EMR_POLYBEZIER, POLYGON, POLYLINE, POLYBEZIERTO, POLYLINETO, POLYPOLYLINE, POLYPOLYGON and each with 16; POLYDRAW, POLYDRAW16, MOVETOEX, LINETO, ANGLEARC, ARC, ARCTO, CHORD, PIE, ELLIPSE, RECTANGLE, ROUNDRECT, SETPIXELV, GRADIENTFILL (rectangles and triangles), EXTFLOODFILL. Paths: BEGINPATH, ENDPATH, CLOSEFIGURE, FILLPATH, STROKEPATH, STROKEANDFILLPATH, FLATTENPATH, WIDENPATH, SELECTCLIPPATH, ABORTPATH. Regions: FILLRGN, FRAMERGN, INVERTRGN, PAINTRGN, EXTSELECTCLIPRGN, OFFSETCLIPRGN, EXCLUDECLIPRECT, INTERSECTCLIPRECT, SETMETARGN. Bitmaps: BITBLT, STRETCHBLT, MASKBLT, PLGBLT, SETDIBITSTODEVICE, STRETCHDIBITS, ALPHABLEND, TRANSPARENTBLT. Text: EXTTEXTOUTA, EXTTEXTOUTW, POLYTEXTOUTA, POLYTEXTOUTW, SMALLTEXTOUT. Objects: CREATEPEN, EXTCREATEPEN, CREATEBRUSHINDIRECT, CREATEMONOBRUSH, CREATEDIBPATTERNBRUSHPT, EXTCREATEFONTINDIRECTW, CREATEPALETTE, SETPALETTEENTRIES, RESIZEPALETTE, REALIZEPALETTE, SELECTPALETTE, SELECTOBJECT, DELETEOBJECT. Colour spaces: CREATECOLORSPACE, CREATECOLORSPACEW, SETCOLORSPACE, DELETECOLORSPACE, SETICMPROFILEA, SETICMPROFILEW, SETICMMODE, COLORCORRECTPALETTE, COLORMATCHTOTARGETW, SETCOLORADJUSTMENT. State: SAVEDC, RESTOREDC, SETMAPMODE, SETWINDOWEXTEX, SETWINDOWORGEX, SETVIEWPORTEXTEX, SETVIEWPORTORGEX, SCALEWINDOWEXTEX, SCALEVIEWPORTEXTEX, SETWORLDTRANSFORM, MODIFYWORLDTRANSFORM, SETBKMODE, SETBKCOLOR, SETTEXTCOLOR, SETTEXTALIGN, SETTEXTJUSTIFICATION, SETPOLYFILLMODE, SETROP2, SETSTRETCHBLTMODE, SETBRUSHORGEX, SETMITERLIMIT, SETARCDIRECTION, SETLAYOUT, SETMAPPERFLAGS, SETLINKEDUFIS, FORCEUFIMAPPING. Others: DRAWESCAPE, EXTESCAPE, NAMEDESCAPE, GLSRECORD, GLSBOUNDEDRECORD, PIXELFORMAT.
  - Their values: pens solid, dash, dot, dash-dot, dash-dot-dot, null, inside frame, user style, alternate; cosmetic, geometric; ends round, square, flat; joins round, bevel, mitre. Brushes solid, hatched (6, plus solid and dithered), pattern, null. Mapping modes text, low and high metric, low and high English, twips, isotropic, anisotropic. 16 binary and 256 ternary raster operations. Text options opaque, clipped, glyph index, right to left, per-letter advances in both directions; alignment left, centre, right, top, bottom, baseline, update position; turned letters.
- **EMF+** (alone or beside EMF records): Header, EndOfFile, Comment, GetDC, MultiFormatStart, MultiFormatSection, MultiFormatEnd; Clear, FillRects, FillPolygon, FillEllipse, FillPie, FillPath, FillClosedCurve, FillRegion, StrokeFillPath; DrawRects, DrawLines, DrawEllipse, DrawArc, DrawPie, DrawPath, DrawCurve, DrawClosedCurve, DrawBeziers, DrawImage, DrawImagePoints, DrawString, DrawDriverString; Object (brush solid, hatch with 53 patterns, texture, linear and path gradient; pen with caps, joins, dashes, compound lines; path; region; image as bitmap or metafile; font; string format; image attributes; custom line cap); Save, Restore, BeginContainer, BeginContainerNoParams, EndContainer, SetWorldTransform, ResetWorldTransform, MultiplyWorldTransform, TranslateWorldTransform, ScaleWorldTransform, RotateWorldTransform, SetPageTransform; ResetClip, SetClipRect, SetClipPath, SetClipRegion, OffsetClip; SetRenderingOrigin, SetAntiAliasMode, SetTextRenderingHint, SetTextContrast, SetInterpolationMode, SetPixelOffsetMode, SetCompositingMode, SetCompositingQuality, SetTSGraphics, SetTSClip; SerializableObject (effects).
- **WMF,** placeable or not, with an EMF inside an escape: META_ARC, CHORD, PIE, ELLIPSE, RECTANGLE, ROUNDRECT, LINETO, MOVETO, POLYGON, POLYLINE, POLYPOLYGON, SETPIXEL, FLOODFILL, EXTFLOODFILL, FILLREGION, FRAMEREGION, INVERTREGION, PAINTREGION, PATBLT, TEXTOUT, EXTTEXTOUT, BITBLT, STRETCHBLT, DIBBITBLT, DIBSTRETCHBLT, SETDIBTODEV, STRETCHDIB, CREATEPENINDIRECT, CREATEBRUSHINDIRECT, CREATEFONTINDIRECT, CREATEPATTERNBRUSH, DIBCREATEPATTERNBRUSH, CREATEPALETTE, CREATEREGION, SELECTOBJECT, DELETEOBJECT, SELECTPALETTE, REALIZEPALETTE, ANIMATEPALETTE, RESIZEPALETTE, SETPALENTRIES, SELECTCLIPREGION, EXCLUDECLIPRECT, INTERSECTCLIPRECT, OFFSETCLIPRGN, SAVEDC, RESTOREDC, SETMAPMODE, SETWINDOWORG, SETWINDOWEXT, SETVIEWPORTORG, SETVIEWPORTEXT, OFFSETWINDOWORG, OFFSETVIEWPORTORG, SCALEWINDOWEXT, SCALEVIEWPORTEXT, SETBKCOLOR, SETBKMODE, SETROP2, SETRELABS, SETPOLYFILLMODE, SETSTRETCHBLTMODE, SETTEXTALIGN, SETTEXTCOLOR, SETTEXTCHAREXTRA, SETTEXTJUSTIFICATION, SETMAPPERFLAGS, SETLAYOUT, ESCAPE, EOF. Letters in code pages, symbol fonts, missing fonts.

**Into the PDF**
- Shrinking: from which resolution, to which, by which method, per direction. Sharing of a picture used twice.
- JPEG, Flate or raw; quality; colour or grey; palette; 1 bit; smoothing flag; masks and premultiplied transparency.
- Colour: profiles, gamma, CMYK, 16-bit, wide-gamut; conversion rounding.
- Metafiles: text as text with which font, lines as lines, when Word gives up and makes a picture, and at which resolution.
- Original size when nothing else gives one (pixels and resolution, default 96). Exif orientation.
- PDF settings: "Standard" or "Minimum size", PDF/A, bitmap text, and printing to a PDF printer against exporting.
- File limits: picture size in pixels, memory, damaged data, blocked formats, links to the web or to missing files.

## Where it can be set
On the picture, in the document settings, and in Word itself: Options > Advanced > Image Size and Quality (Discard editing data, Do not compress images in file, Default resolution), Print (draft quality, drawings off), "Show picture placeholders". Compress Pictures: only this picture, delete cropped areas, high fidelity, 330, 220, 150, 96 ppi, default resolution.

## Works together with
- Size on the page (48, 49), crop and recolour (51), turning, groups with odd scaling (56), tiling (54), soft edges and effects (54).
- Fonts (4, 5) and font replacement in metafiles and SVG. Theme colours in icons (25).
- Objects, controls and ink (69), charts' `fallbackImg` (67), SmartArt (68): stored previews.
- The reference environment: printer, resolution, codecs.
- 26 picture bullets. 43 page background. Also 41, 57, 58, 70, 71, 72, 74, as their entries say.

## Extremes
- 1×1, 1×10000, 20000×20000 pixels; printed at 0.1 in and 22 in; 1 dpi, 0 dpi, 10000 dpi; different resolution per direction.
- All transparent, half transparent, one see-through pixel; alpha 0 with colour behind it.
- One colour, two colours, 256, noise, a gradient, a screenshot; just below and above every size at which Word changes its method.
- The same file ten times at different sizes, crops and colours; two files with the same pixels.
- Wrong name ending; empty file; cut off file; text file called `.png`; picture missing, linked only, link broken.
- Metafile with a size of 0, upside-down window, huge coordinates, no placeable header, text only, one bitmap only.
- SVG without size, with percent sizes, without PNG stand-in, with external files.

## Questions for step 2
1. Which formats and variants does the reference Word show, and what does it print for the others?
2. What size does a picture get when the document doesn't state one, for each kind of resolution data?
3. When does Word shrink a picture, to what size, by which method, for each colour kind?
4. How does it choose between JPEG, Flate and raw, and between grey, RGB, palette and 1 bit?
5. What exactly happens to transparency, in pixels and mask, when shrinking, recolouring and compressing?
6. Which colour profiles, gamma values and rendering intents count?
7. Is Exif or TIFF orientation followed? Which frame or page of a file with several is shown?
8. When are two uses merged into one picture in the PDF, and at which size?
9. For each EMF record and value: what is drawn in the PDF?
10. When a file holds both EMF and EMF+, or an EMF inside a WMF, which is played?
11. Where do frame, bounds, window and viewport put the drawing within its box?
12. Which fonts, letter positions and replacements does text in metafiles get?
13. Does Word print an SVG's vectors or its stand-in? Which SVG features are drawn?
14. Do `cstate`, `dpi`, `a14:useLocalDpi`, `w14:defaultImageDpi` and `w:doNotAutoCompressPictures` change the PDF of a file that isn't saved again?
15. → [48](48-inline-pictures.md), question 11. Where do `descr` and `alt` show, also inside charts and SmartArt?
16. Do printing and exporting to PDF, "Standard" and "Minimum size" give different pixels?
17. Are pictures in headers, bullets, fills, charts, equations' objects and page backgrounds treated the same?
18. The same for each EMF+ record?
19. The same for each WMF record?
20. Which records make Word turn a metafile into pixels, or not show it at all?
21. How is CMYK, Lab and 16-bit colour converted?
