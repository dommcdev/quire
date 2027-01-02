# 56. Groups and canvases
Objects made of other objects: how place, size, turning and mirroring of the whole reach the parts. Also graphic frames, tables of DrawingML and "locked canvas" pasted from PowerPoint. Parts themselves are [53](53-shapes-lines-arrows.md), [55](55-text-boxes.md), [51](51-crop-rotate-recolour.md), [67](67-charts.md), [68](68-smartart.md). VML groups: drawing in [57](57-vml-wordart-watermarks.md), sizes here.

## Settings
**Group**, `wpg:wgp` (outer) and `wpg:grpSp` (nested), both `wpg:CT_WordprocessingGroup/`
- `wpg:grpSpPr` (`a:grpSpPr`) > `a:xfrm` `rot` `flipH` `flipV` with `a:off` `x` `y`, `a:ext` `cx` `cy` and the inner coordinates `a:chOff`, `a:chExt`. Absent, or `a:chExt` 0.
- Group fill (`a:solidFill` … for `a:grpFill`), effects `a:effectLst`, `a:scene3d`, `bwMode`.
- `wpg:cNvPr` `id` `hidden`; `a15:nonVisualGroupProps` `isLegacyGroup` (a canvas or group from older files).
- Order of parts in the file = drawing order.

**Canvas**, `wpc:wpc`: `wpc:bg` (fill, effects), `wpc:whole` (outline `a:ln`, effects), parts, `wpc:graphicFrame`; `a14:isCanvas` `val` marks one in DrawingML. In VML: `v:group` `editas="canvas"` with a transparent first shape of type 75.

**Frame**, `wpg:graphicFrame` or `a:graphicFrame`: `wpg:xfrm` with `rot` `flipH` `flipV`, holding a chart, SmartArt or table.

**VML group**, `v:group`: `style` size and place, `coordsize` (absent = 1000,1000), `coordorigin` (absent = 0,0); parts placed by `left`, `top`, `width`, `height` in those units; `rotation`, `flip`; `o:tableproperties`, `o:tablelimits` (a drawn table of old versions).

**Locked canvas**, `lc:lockedCanvas` with `a:nvGrpSpPr`, `a:grpSpPr`, `a:sp` (`a:nvSpPr`), `a:txSp` (`a:useSpRect` or `a:xfrm`), `a:cxnSp` (`a:nvCxnSpPr`), `a:pic` (`a:nvPicPr`), `a:graphicFrame` (`a:nvGraphicFramePr`), `a:grpSp`. Its text is `a:txBody`, so it follows DrawingML text rules (68).

**DrawingML table**, `a:tbl`, pasted from PowerPoint or inside a locked canvas
- `a:tblGrid` > `a:gridCol` `w`; `a:tr` `h`; `a:tc` `rowSpan` `gridSpan` `hMerge` `vMerge`.
- `a:tblPr` `rtl` `firstRow` `firstCol` `lastRow` `lastCol` `bandRow` `bandCol`, with `a:tableStyle` or `a:tableStyleId`.
- `a:tcPr` `marL` `marR` (absent = 91440) `marT` `marB` (absent = 45720) `vert` `anchor` `anchorCtr` `horzOverflow`; lines `a:lnL`, `a:lnR`, `a:lnT`, `a:lnB`, `a:lnTlToBr`, `a:lnBlToTr`; `a:cell3D` `prstMaterial`; fills. Newer `headers` names header cells.
- Styles `a:tblStyleLst` `def` > `a:tblStyle` `styleId` `styleName`: `a:tblBg`, `a:wholeTbl`, `a:band1H`, `a:band2H`, `a:band1V`, `a:band2V`, `a:firstRow`, `a:lastRow`, `a:firstCol`, `a:lastCol`, `a:seCell`, `a:swCell`, `a:neCell`, `a:nwCell`; each `a:tcTxStyle` `b` `i` (on, off, def) and `a:tcStyle` > `a:tcBdr` with `a:left`, `a:right`, `a:top`, `a:bottom`, `a:insideH`, `a:insideV`, `a:tl2br`, `a:tr2bl` (`a:CT_ThemeableLineStyle/`: a line or a theme reference).
- Scale elsewhere (`a:sx`, `a:sy` `n` `d`): fractions.

## Not in the file
- Arithmetic of nested scaling and turning, and where each step rounds (EMU, twips, dots).
- What scales with the group: line width, dashes, arrowheads, text, insets, shadows, picture crops, shape handles.
- A part turned by 45° to 135° or 225° to 315° in an unevenly scaled group: size is taken with width and height swapped.
- Clip of a canvas: are parts beyond the edge cut?
- Frame of the group: `a:ext` or the parts' real extent.
- Effects of a group: one picture for the whole.

## Where it can be set
Directly. Group text boxes take text settings of each box. Canvas size in Format Drawing Canvas: Fit, Expand, Scale Drawing. Diagrams of Word 2003 are VML groups (68).

## Works together with
- Place, wrapping, size (48, 49, 50): of the group as a whole; outline of the group for tight wrapping.
- Text boxes (55) in scaled and turned groups; growing boxes inside a group.
- Fills across the group and effects (54); pictures (51, 52: shrinking by final size).
- Charts (67), SmartArt (68), ink and 3-D models (69) as parts.
- Modes (2): canvas in old modes; files saved as both DrawingML and VML.
- 57 the same groups in the old form. Also 53, 73, as their entries say.

## Extremes
- Nested three or more deep; each level turned, mirrored and scaled differently.
- Group 0 wide or high (only a line); `a:chExt` 0 in one direction; part outside the group's frame; negative `a:chOff`.
- Scale 1/1000 and 1000; widths that round away.
- Empty group, one part, hidden part, hundreds of parts, an unknown part with `mc:AlternateContent`.
- Canvas with fill, line, without any; inline and floating; in a cell narrower than it; larger than the page.
- Mirrored group with text, pictures, arrows, shadows; part turned 44.99°, 45°, 90°, 134.99°, 135°, 225°, 315°.
- Group in a header behind text; group with a linked text box.
- DrawingML group and VML fallback with rounded coordinates.

## Questions for step 2
1. How exactly does a part's place and size follow from the group's numbers, and where does it round?
2. How do turns and mirrors add up over levels, and when are width and height swapped?
3. What does uneven scaling do to turned parts?
4. Do line widths, dashes, heads, effects and insets scale? Does text?
5. What is drawn when `a:xfrm`, `a:chOff` or `a:chExt` is missing or 0?
6. Is anything cut at the edge of a group or canvas?
7. Which box of the group counts for place, wrapping and line height?
8. How are `wpc:bg` and `wpc:whole` drawn, and is a canvas without them visible?
9. Do text boxes in groups grow, and does the group then grow?
10. How are group fills and effects drawn with overlapping parts?
11. How are charts and SmartArt in a group drawn when it's scaled, turned or mirrored?
12. How does Word draw `lc:lockedCanvas`, its `a:txSp`, and its text?
13. Does Word draw `a:tbl`, and by which rules for widths, heights, borders, styles?
14. Do VML groups with `coordsize` and turned parts give the same places as DrawingML?
15. Do `isLegacyGroup` and `isCanvas` change the frame, the clipping or the scaling of parts?
16. What is drawn for `o:tableproperties` tables?
