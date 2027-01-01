# What we measured in Word, and what is built

Each file holds rules measured in Word under the [reference environment](../reference-environment.md), with the experiments behind them. **Blind** means the rules predicted new documents before Word printed them. Update this table when a rule is built.

| Rules | Evidence | In Quire |
| --- | --- | --- |
| [Plain text](word-text.md): sizes, letters, lines, page ends | Blind | Built. The four plain pages are exact |
| [Pages](word-pages.md): paper, headers, footers, sections, notes, document grid | Blind, 61 of 62 typical documents on text and pages | Page scale, the document grid, most note rules and left-aligned field results are built. Vertical alignment is built. Right and centred field results and how notes split aren't |
| [Pictures](word-images.md): size, position, wrapping, pixels | Blind, 59 of 64 on placement | Size, position, crops, JPEG and transparency are built. Shrinking large pictures, palettes and GIF masks are built too. Wrapping, text boxes, shrinking small or cropped pictures, and recolouring aren't |
| [Rows split across pages](word-row-splits.md) | Blind, 44 of 60 on lines. Each rule says whether it is confirmed | Partly built (5,069 of 5,760 lab documents on the right pages, 1 January 2027): splitting, widow/keep, `cantSplit`, `trHeight`, headers, `vMerge` and cut borders were already in; auto/zero row heights, row `pageBreakBefore`, and paragraph spacing at a cut were built from this file. A repeated header over a tall `atLeast` row is not |
| [Lists, tabs, indents, paragraph borders](word-lists.md) | Mostly blind | Labels, tabs, leaders, paragraph borders and shading are built |
| [Table widths](word-table-widths.md) | Partly blind | Autofit widths are built. Nested tables are unmeasured |
| [Table rows](word-table-rows.md) | Partly blind, 790 of 828 baselines | Row heights, solid borders and cell shading are mostly built |
| [Mixed text](word-scripts.md): bold, italic, accents, fallback, Chinese marks | Partly blind | Partly built. Chinese marks at line ends are. Other East Asian and right-to-left lines are unmeasured |
| [Shapes](word-objects.md) | Replaced by Pictures, except its earlier notes | See Pictures |
| [Charts](word-charts.md): gridlines, background, pie slices | Word's stored PDFs and synthetic prints | Interior gridlines on printer dots, white background, cubic pie rims built; bar edges and chart text not yet |
| [Formulas](word-formulas.md): Office Math spacing, fences, bars | Synthetic documents printed in Word, corpus PDFs | Partly built |
| [Embedded previews](word-metafiles.md): EMF rectangles, pens, bitmaps, opaque and turned text | Word's stored PDFs; a count of every preview in the test documents | Rectangles, wide, alternate and geometric pens, `StretchDIBits`, opaque and quarter-turned text built; WMF not yet |
| [Shadows, glow and gradients](word-effects.md): when Word makes a picture, gradient geometry, effect picture box and pixel size | Random lab of 144 one-shape documents printed in Word, plus probes | Real PDF shadings for linear/circle gradients, effect picture pitch and box, see-through sharp shadows as pictures built; rect/shape path gradients, shape soft edge, inner shadow and reflection not yet |

[Architecture audit](architecture-audit.md) and [placement plan](placement-plan.md) explain how the layout code came to be as it is.

## Telling old rules from measured ones

Most layout code is from before the restart of 28 December 2026 (`e9b7d677` is the last commit before it). Many of its comments say "measured in Word" too, but that often meant one document or a few experiments scored with loose tolerances. `git blame` shows the age of a rule. **Treat an older rule as unproven unless a file above covers it**, and replace it rather than adding to it when a measured rule contradicts it.
