# 69. Embedded objects, controls and ink
Things Word shows by a stored picture or draws for another program: OLE objects, old equations and charts, ActiveX controls, signature lines, ink, 3-D models, web video, unknown contents. The picture itself is [52](52-picture-formats.md); fields (`EMBED`, `LINK`) area 58; form fields and content controls area 60.

## Settings
**OLE object,** `w:object` `w:dxaOrig` `w:dyaOrig` (twips), holding
- a VML shape (`o:ole`, `o:oleicon`, `v:imagedata`) and `o:OLEObject` `Type` (Embed, Link) `ProgID` `ShapeID` `DrawAspect` (Content, Icon) `ObjectID` `r:id` `UpdateMode` (Always, OnCall; in `w:updateMode` always, onCall) > `o:LinkType` (Picture, Bitmap, EnhancedMetaFile; absent = Bitmap), `o:LockedField`, `o:FieldCodes`. Without `r:id`, `ObjectID`, `ProgID` or `ShapeID`, Office shows a fixed picture;
- or `w:drawing` with `w:objectEmbed` `w:drawAspect` `w:progId` `w:shapeId` `w:fieldCodes` `r:id`, or `w:objectLink` with also `w:updateMode` `w:lockedField`; `w:movie` in old files.
- Programs: Excel, PowerPoint, Visio, Word, Equation Editor 3.0 and MathType, Microsoft Graph, Organization Chart, WordArt 2, Paint, packages (any file as an icon), PDF, sound, video. Binary or Open XML parts.
- In DrawingML: `a15:objectPr` `objectId` `isActiveX` `linkType`, `a14:compatExt` `spid`.

**Control,** `w:control` `w:name` `w:shapeid` `r:id`, with a VML or DrawingML shape and its picture; `ax:ocx` `classid` `license` (a key, never drawn) `persistence` (persistPropertyBag, persistStream, persistStreamInit, persistStorage) `r:id` > `ax:ocxPr` `name` `value` > `ax:font`, `ax:picture`.
- Forms 2.0: label, text box, combo box, list box, check box, option button, toggle button, command button, frame, tab strip, multipage, scroll bar, spin button, image; also HTML form controls, calendar, media player. Each with size, caption, colours, font, border, value, picture.

**Signature line,** `o:signatureline` or `a15:signatureLine` `issignatureline` (`isSignatureLine`) `id` `provid` (`provId`) `signinginstructionsset` (`signingInstructionsSet`) `allowcomments` (`allowComments`) `showsigndate` (`showSignDate`) `suggestedsigner` (`suggestedSigner`) `suggestedsigner2` (`suggestedSigner2`) `suggestedsigneremail` (`suggestedSignerEmail`) `signinginstructions` (`signingInstructions`) `addlxml` (`addlXml`) `sigprovurl` (`sigProvUrl`) `v:ext`: on a picture that shows name, line and cross. Signed: another picture in the signature part.

**Ink**
- `w14:contentPart` (in `wps`, `wpg`, `wpc`; also `a14:contentPart`, `cdr14:contentPart`) `r:id` `bwMode`, with `a14:xfrm` (`cdr14:xfrm`) `rot` `flipH` `flipV`; `w14:cNvPr`, `a14:cNvPr` `id` `name` `descr` `title` `hidden`; `w14:cNvContentPartPr`, `a14:cNvContentPartPr`, `cdr14:cNvContentPartPr` `isComment`; holders `a14:nvContentPartPr`, `cdr14:nvContentPartPr`, `cdr14:nvPr`. Word writes a PNG or EMF fallback beside it. A content part may hold other XML than ink.
- Old ink: `o:ink` `i` (packed strokes) `annotation`, with a picture.
- `inkml:ink` `documentID` > `inkml:definitions`, `inkml:context` `contextRef` `canvasRef` `canvasTransformRef` `traceFormatRef` `inkSourceRef` `brushRef` `timestampRef`, `inkml:inkSource` `manufacturer` `model` `serialNo` `specificationRef` `description` (with `inkml:sampleRate` `uniform`, `inkml:activeArea` `size` `height` `width` `units`, `inkml:srcProperty`, `inkml:channelProperties` > `inkml:channelProperty` `channel` `name` `value` `units`), `inkml:traceFormat` > `inkml:channel` `name` `type` `default` `min` `max` `orientation` `respectTo` `units`, `inkml:intermittentChannels`.
  - Channels: X, Y, Z, F, TP, BP, S, B1, B2, B3, B4, E, OTx, OTy, OA, OE, OR, RP, RR, RY, C, CR, CG, CB, CC, CM, CY, CK, W, T, SN, TW, TH, TC; integer, decimal, boolean; +ve, -ve. Properties: threshold, resolution, quantization, noise, accuracy, crossCoupling, skew, minBandwidth, peakRate, distortion.
  - Units: m, cm, mm, in, pt, pc, em, ex; 1/m, 1/cm, 1/mm, 1/in, 1/pt, 1/pc, 1/em, 1/ex; s, ms; 1/s, 1/ms; Kg, g, mg, N, lb; 1/Kg, 1/g, 1/mg, 1/N, 1/lb; deg, rad; 1/deg, 1/rad; %, dev, none; 1/%, 1/dev.
  - Pens, `inkml:brush` `brushRef` > `inkml:brushProperty` `name` (width, height, color, transparency, tip, rasterOp, antiAliased, fitToCurve, ignorePressure) `value`; tip ellipse, rectangle, drop; `rasterOp` black, notMergePen, maskNotPen, notCopyPen, maskPenNot, not, xOrPen, notMaskPen, maskPen, notXOrPen, noOperation, mergeNotPen, copyPen, mergePenNot, mergePen, white (`maskPen` is the highlighter). Effects `inkEffects`: none, pencil, rainbow, galaxy, gold, silver, lava, ocean, rosegold, bronze; with `anchorX`, `anchorY`, `scaleFactor`.
  - Strokes, `inkml:trace` `type` (penDown, penUp, indeterminate) `continuation` (begin, end, middle) `priorRef` `contextRef` `brushRef` `duration` `timeOffset`: numbers, with `'` and `"` for differences, `*`, `?`, `!`, hex, and T, F. `inkml:traceGroup`, `inkml:traceView` `traceDataRef` `from` `to`.
  - Changes of coordinates: `inkml:canvas`, `inkml:canvasTransform` `invertible`, `inkml:mapping` `type` (identity, lookup, affine, mathml, product, unknown) `mappingRef`, `inkml:bind` `source` `target` `column` `variable`, `inkml:table` `apply` (absolute, relative) `interpolation` (floor, middle, ceiling, linear, cubic), `inkml:matrix`.

**3-D model,** `am3d:model3d` `r:embed` `r:link`, with a picture `am3d:raster` `rName` `rVer` > `am3d:blip` `r:embed` `r:link` `cstate`, and `am3d:spPr` `bwMode`.
- `am3d:camera` > `am3d:pos` `x` `y` `z`, `am3d:up` `dx` `dy` `dz`, `am3d:lookAt`, `am3d:orthographic` or `am3d:perspective` `fov`, `am3d:sz` `n` `d`.
- `am3d:trans` > `am3d:meterPerModelUnit`, `am3d:preTrans`, `am3d:scale` (`am3d:sx`, `am3d:sy`, `am3d:sz`), `am3d:rot` `ax` `ay` `az`, `am3d:postTrans`.
- `am3d:objViewport` `viewportSz` or `am3d:winViewport`. Lights `am3d:ambientLight` `enabled`, `am3d:ptLight` `rad`, `am3d:spotLight` `spotAng`, `am3d:dirLight` `angularRad`, `am3d:unkLight`, with `am3d:clr`, `am3d:illuminance` or `am3d:intensity`.
- Its attributes `liveFeedProps` (live camera) and VML `oleid` are in Microsoft's newest documents but not in our item list.
- Animated models: `a3danim:embedAnim` `animId`, `a3danim:posterFrame` `frame`, `a3danim:animPr` and `aanim:animPr` `name` `length` `count` (or indefinite) `auto` `offset` `st` `end`. Microsoft: the `a3danim:posterFrame` is what's shown on paper.

**Others:** web video (`wp15:webVideoPr` `embeddedHtml` `h` `w`), online content (`woe:oembed` `oEmbedUrl` `mediaType` `picLocksAutoForOEmbed`, `aoe:oembedShared` `srcUrl` `type`) and add-in frames are pictures on paper; a graphic of unknown kind shows its fallback; HTML and RTF imported by `w:altChunk` are text, [71](71-imported-content.md).
- Add-in frame, `we:webextensionref` to `we:webextension` `frozen` with a saved picture `we:snapshot`; the rest serves the program: `we:reference` and `we:alternateReferences` (`id`, `version`, `store`, `storeType`), `we:properties` > `we:property` `name` `value`, `we:bindings` > `we:binding` `id` `type` `appref`.

## Not in the file
- Whether Word prints the stored picture, or asks the program or its own drawing (ink, controls) for a new one, also when nothing was activated.
- Links updated on opening (`UpdateLinksAtOpen`) or before printing (`UpdateLinksAtPrint`).
- Size when shape, `w:dxaOrig` and picture disagree.
- Ink: smoothing, pressure to width, tip shapes, overlap of transparent strokes, effects pictures, drawn as vectors or pixels; order against the text.
- Controls drawn by Windows: theme, font, screen resolution, state at opening.
- Icons and their captions; whether an object without its program prints.
- Protected view, macros and controls blocked by settings.

## Where it can be set
On the object; its shape (crop, border, turn, wrapping); Word's Insert Object, Paste Special and Convert dialogs; options "Update automatic links at open", "Print drawings", "Show field codes".

## Works together with
- Place and line (48, 49, 50), pictures and metafiles (51, 52), VML (57), groups (56).
- Equation objects in a text line: `w:position` lowers them (8, 20). Charts of `.doc` (67).
- Fields (58), tracked changes and ink comments (61), form protection and locked content (60).
- Modes (2): ink in 11 to 14 is only a picture.
- 54 effects on 3-D models and objects. Also 70, 72, 73, 74, as their entries say.

## Extremes
- Stored picture missing, empty, damaged, or of another size; object part missing; link broken; unknown program.
- Shown as icon; `w:dxaOrig` 0 or over 22 in; cropped or turned object; object in a header, footnote, cell, text box.
- Control without picture, hidden, in every state, in a protected form; font missing.
- Ink with one point, no pressure, thousands of strokes, a highlighter over text, metallic pens, turned and mirrored, a broken stroke, no fallback.
- Model without picture or with an old one; animated model.
- Signature line unsigned, signed, signature invalid.
- Fallback and ink that differ.

## Questions for step 2
1. For each kind of object, does Word print the stored picture, or something new?
2. Which size and crop does an object get when its numbers disagree?
3. Does the same EMF or WMF print alike as a picture and as an object's preview: lines or pixels, clip, scale, place on the line?
4. What does Word print for an object with a missing picture, part, program or link?
5. Does Word update links when opening for printing, in the reference settings?
6. Which controls are drawn live, how do they look in each state, and when is the stored picture used?
7. Where do controls and objects stand on the line, and how high is it?
8. Does Word print ink from its strokes or from the fallback? How do widths, pressure, tips, colours, transparency and effects look? Do strokes get thicker when the ink is enlarged?
9. How are ink coordinates (`inkml:traceFormat`, canvas changes, units) turned into places on the page?
10. Does `isComment` ink print, and do ink comments in the margin?
11. What prints for a 3-D model: always its picture, or a fresh drawing? At which crop and size? What if the picture is missing? Do its effects and tight wrapping follow the model's outline?
12. What prints for signature lines, before and after signing?
13. How are web videos, online content, add-in frames, movies and unknown graphics printed: which picture, at whose size, with a play button?
14. Is old ink (`o:ink`) drawn from its strokes?
15. Are embedded charts and workbooks (Graph, Excel) printed from the picture, also with "Update" on?
16. What colours does a highlighter stroke (`maskPen`) give over text, shading, pictures and other strokes?
