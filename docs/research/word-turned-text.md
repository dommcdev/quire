# Turned text: cells, frames and shapes with vertical writing

Rules measured in Word's stored PDFs of the corpus documents named in issue #69
(`tdf124261`, `tdf128399`, `tdf86374`, `table-btlr-center`, `cell-btlr`,
`tdf154703_framePrTextDirection`, `TextFrameRotation`, `btlr-textbox`,
`tbrl-textbox`, `btlr-frame-vml`, `layout-flow-alt-alone`, `fdo69636`,
`fdo76979`, `tdf139418`, `tdf127118`), and in a random lab of 72 documents
(modes 15 and 14; cells `btLr`/`tbRl`/`tbRlV`, shapes `vert`/`vert270`/`eaVert`
and turned shapes, `w:framePr` with a text direction, VML `layout-flow`).

## Letters and lines are whole dots apart

A turned line's letters take the same whole-dot advances as a level line's,
counted from where the line starts, and its lines are whole dots apart,
counted from the first line. Where the first line and the line's start stand
is exact container geometry (cell margins, shape insets, alignment), not a
whole dot on the page: a shape's baseline can stand 0.42 dots from the page's
grid while its letters are whole dots apart along it.

Evidence: in `cell-btlr` the letters stand 0, 26, 77, 97, 143, 169, 189 and
235 dots from the line's start; in `btlr-textbox` 0, 42, 63, 91, 131 and 162;
in `tbrl-textbox` and `layout-flow-alt-alone` every advance is a whole number
of dots too, with the same text-operation adjustments as level text. Line
spacing is whole dots in `table-btlr-center` (138 dots) and `cell-btlr`
(125, then 124 dots). Building this took 666 baseline errors out of the
corpus compare and lost nothing (exact 998 before and after, worse 0);
the documents are not exact yet because where the first line stands, and
where a line starts along its box, are still off by up to about half a dot
in some containers.

Not yet measured: where the first baseline stands in each container and
alignment, where a centred or right-aligned turned line starts, underlines
and shading of turned text (still drawn exact), East Asian letters that stay
upright, and merged cells.
