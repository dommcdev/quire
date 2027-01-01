# How Word lays out table rows

Measuring Word 16.0.20729 (en-US), Microsoft Print to PDF 600 dpi, compatibility mode 15 unless a mode is named. Lab: `quire-corpus/sweep/solo-table-rows/` (generators `q1*.py`, model `model.py`, PDF reader `ex.py`). All coordinates are whole dots (1/600 in = 0.12 pt), top-down; the PDF numbers are inverted with `wordtext.Page`.

## State and next steps

- **Done:** Q1 mostly measured, including a first Q1 blind run (seed 7101, 80 documents, 828 baselines): **790 of 828** exact. All 38 misses are in 3 documents that combine a cell `tcBorders` with explicit `nil`/missing sides and different cell bottom margins (unresolved border-ownership interaction, see below).
- **Next:** finish Q3 style-priority/edge checks, build final model + `predict.py`, fresh blind run.
- **Q2 measured** (`q2.py`, 61 documents); **Q4 measured** (`q4.py`, `q4b.py`, 48 documents); **Q5 measured** (`q5.py`, `q5b.py`, 24 documents); **Q7 measured** (`q7.py`, `q7b.py`, 34 documents); **Q6 measured** (`q6.py`, `q6b.py`, `q6c.py`, 49 documents).
- Q1 rules below are *likely*; the core automatic-height/baseline rules match the blind run wherever that edge is absent.

## Rules so far (mode 15; modes 11–15 agree in all tests)

### Units and tables
- A table placed at the top of the body starts at `snap(top margin twips / 2.4)` dots; table left edge for geometry is the left margin (old modes shift text differently; see Q3).
- Border width in **layout** for `w:sz=S` eighths of a point: `tw = floor(2.5·S)` integer twips (so odd S loses 0.5 twip), converted with `snap(tw/2.4)` dots. Style multipliers (on that base `tw`, at S=12: base 30):
  single/thick/dotted/dashed/dotDash/dotDotDash/dashSmallGap = 1; double = 3; triple = 5;
  thinThickSmallGap = base+30; thinThickMediumGap = 2·base; thinThickLargeGap = base+45;
  thinThickThinSmallGap = base+60; thinThickThinMediumGap = 3·base; thinThickThinLargeGap = 2·base+60;
  wave = max(60, 2.5·base)?; doubleWave = max(105, 3.5·base)? (waves only tested at S=3,5,7,12).
  (Exact compound-style formulas and odd-S rounding still to recheck in Q3.)
- `tblCellMar` defaults from the template's TableNormal: top/bottom 0, left/right 108 twips. Per-cell `tcMar` overrides only the sides it names; omitted sides inherit the table margins. A value of 0 is a real override.

### Row top offset and text baseline
For each row:
- Effective top border of cell i: its `tcBorders/top` if present (including `val=nil` → 0), else table `top` for row 0, table `insideH` for later rows.
- Previous row's bottom border (row > 0): previous cell's `tcBorders/bottom` if present else table `insideH`.
- `topcomp_i = snap(top_border_i/2.4) + snap(top_margin_i/2.4)`; the row's **shared text top offset** is
  `off = max( max_i(topcomp_i), max_i(previous_bottom_border_i) )` (previous term only for rows > 0). All cells start at `row_top + off`, even cells with smaller borders/margins.
- A cell's paragraph stack is laid out with the text rules of `word-text.md`: line box (single/multiple/exact/atLeast), space before/after, paragraph spacing = max(after, next before), line tops add exact `box.height + snap(after)` in 1/4096 pt; baseline uses `baseline(line_top_exact, box, after)`.
- Empty paragraph takes the height of its paragraph-mark font (from `pPr/rPr`; default Calibri 11 in a cell with no runs).
- Row height (automatic) = `off + max_i(content_height_i) + snap(max_bottom_margin/2.4)`, where content height is the exact sum of box heights and snapped space-after down the cell. Bottom margin is the max over cells (per-cell `tcMar` overrides). Top margins/borders combine per cell before the max (tested: cell with top border 24 + margin 0 and another with border 4 + margin 70 shifts all text by max(25, 10.4+? ) etc).

### Automatic height checks
Verified on 100+ single-property documents: 20 border widths 1–20 (odd widths fix the floor-twips rule), all widths up to S=48, all table cell margin 0–240 twips, per-cell margins, two paragraphs/multiple lines, space before/after, line exact/atLeast/multiple, fonts Calibri/TNR/Verdana. A blind run (80 docs, random fonts/sizes/mixed runs/spacing/margins/cell borders/modes 11–15, 828 lines) matched **790/828** baselines. The 3 failing docs combine a cell with explicit `nil` bottom/top border and another cell with a smaller explicit bottom margin; in one, the row's bottom margin appeared smaller than the table margin (e.g. 166 vs 225 twips) and in another the boundary border was painted above the next grid line instead of below. This is border ownership/conflict, to resolve in Q3.

## Q2. Row height minimum and exact (`w:trHeight`)

`w:val` is in twips; `h = snap(val/2.4)` dots. **Missing `w:hRule` behaves like `atLeast`** (`no_rule_300` grows, `no_rule_100` does not). Explicit `hRule="auto"` ignores `w:val` (always the automatic height).

- **`atLeast`**: row height = `row_off + max(max_i(content_height_i), h) + snap(max_bottom_margin/2.4)`, i.e. `w:val` competes with the **cell content height only**, not with borders or margins. Checked at borders sz 4 and 24, margins 0 and (100,100), 1 and 2 lines, values 0–500 twips around the thresholds. Example: Arial 10 pt line height 95.825 dots = 230 twips; `atLeast 230` leaves row at auto 100 dots, `235` makes it 102.083, `240` 104.167; with top/bottom margins 100 + border 24, `240` gives 125 dots (25+100).
- **`exact`**: row height = `h + snap(max_bottom_margin/2.4)` — **top border and top margin are not in the row height**, though they still place the text: text top is still `row_top + row_off`. Evidence: margins 100/100 border 4, `exact 200` gives grid step 125 dots (83.333+41.667), `exact 300` 166.667; border 24 margins 0, `exact 200` 83.333; top border 24+exact 200 text baseline still uses top offset 25 (baseline 703) while next row starts at 683.3.
- Text and clipping with `exact`: cell content is clipped to the rectangle from its text top to `row_top + h` (available height `h − cell_top_offset`). If that available height is ≤ 0, Word emits no text ops at all for the cell (`ex_m100_100`: h=41.67, offset 45.83); if positive, all lines are emitted (even ones below the box) under a clip rectangle and pixels outside are hidden (`ex_m100_200`, `ex_2l_300`). All lines under a positive available height were present in the PDF.

## Q4. Vertical alignment in cells (`w:vAlign`)

All cells of a row share the row's text top (`row_top + off` from Q1). Let `H_i` be a cell's exact content height (including space before the first paragraph and space after the last). Let `area` be the height available to content from that shared text top:
- automatic row: `area = max_i(H_i)`
- `atLeast` row: `area = max(max_i(H_i), h)`
- `exact` row: `area = h − off` (top offset includes shared top border and top margin; bottom margin is not in `area`).

Then `free_i = area − H_i`. If `free_i > 0`:
- `top` (or omitted): shift 0
- `center`: shift `snap(free_i/2)`
- `bottom`: shift `free_i` (exact 1/4096 pt value, not separately snapped).
Shift is added to the top of the cell's whole paragraph stack before baselines are computed. If `free_i ≤ 0`, no shift. Cell's own top/bottom margins do not change `free_i`; only the row-wide shared offset/margins enter through `area`/`off`. Verified: 3/4-line automatic rows, `exact` 200/300/400 with borders 4 and 24, `atLeast 500/1000`, margins 0/100/200/300, two-paragraph cells, and cells with bottom margin 300. In exact rows with too little room, `free≤0` so all alignments stay at top.

## Q5. Cells merged down (`vMerge`)

A vertical merge is a restart cell in one row and continuation cells below it (continuing text in continuation cells is ignored; an ignored continuation paragraph does not add height, but its row margin/border properties still take part in that row's shared offset/margins).
- The merged cell's paragraph stack starts at the **restart row's shared text top** and flows continuously at normal line spacing across all rows of the span (continuation rows' top offsets do not shift the merged text).
- Base row heights are computed normally for every row (Q1/Q2/Q4 rules, using non-continued cells/content for content height; row offset/margins still include the continuation cell's `tcMar`/borders). The merged content is then measured against the span: its content top is the restart row's text top; required bottom = content top + `H_merged` + **bottom margin of the last (continuation) cell**.
- If that required bottom exceeds the sum of the base row heights of the span, the **whole excess is added to the last row of the span** (rows above keep their heights). This was checked with 2/3-row spans, right-hand rows of 1, 2 or 3 lines, unequal row heights, a span starting at row 1 of a table, and an `atLeast` row in the middle. With two merged cells of different spans (`two_merges`, 3 rows, col0 spans 3 rows with 4 lines, col1 spans 2 rows with 2 lines), rows 0–1 stayed 100 dots and row 2 received the whole excess. Exact-height rows do not grow: `exact_last` (last row exact) and `H_exact_m3` clip the merged text once its span ends; `exact_first` keeps row 0 exact and adds the excess to the last auto row.
- Vertical alignment of a merged cell (`center`/`bottom`) uses the whole span: `area = Σ row_heights − restart_row_off − bottom_margin_of_last_cell`; `free = area − H_merged`; same shift formula as Q4. Verified with right rows 3+1 lines, center/bottom, and margins 100 top/bottom at restart + 50 at continuation (`area` 450 dots, free 354.18, center baseline +177, bottom +354).

## Q7. Cell spacing (`w:tblCellSpacing`)

Measured with `tblCellSpacing w:w=S w:type="dxa"` (S=0,20,40,60,100,150,200,300 twips), 1–3 equal columns, 2 rows, borders single 4/8 or nil, table margins 0/100/200, and cell `tcCellSpacing` (ignored). Write `s = S/2.4` dots and **gap `g = 2s` = 2S twips**. The value is double the nominal spacing on every side of a cell.

- **Table frame.** The table's outer border keeps the nominal table rectangle/width (`W = sum cols`), but its height grows: `total_height = outer_top_bw + Σ_rows cellbox_height + (rows+1)·g + outer_bottom_bw` (with outer border thickness on top and bottom; outer border is drawn as one frame around the whole expanded table, at the same left/right edges as without spacing). Measured outer heights: one-col 2 rows border 4: 217, 267, 317, 367, 467, 592, 717, 967 dots for S=0,20,40,60,100,150,200,300 — formula `2·4.167 + (n+1)·g + n·104.158` gives exactly these.
- **Each cell gets its own border box** (all four sides, from its resolved borders) instead of shared borders. Gap between the table frame and the first/last cell box and between adjacent cell boxes is `g` dots (`2S` twips) each way. A cell box's height = `cell_top_border + top_margin + content_H + bottom_margin + cell_bottom_border` (compare Q1's auto row, which includes only the top border); the row pitch is `max_cellbox_height_row + g`. Example border 4, Arial 10 one line: cellbox 104.167, pitch `104.167 + g` (188 dots at S=100); a 2-line row adds 95.825 to pitch.
- **Text origin.** Vertical: `text_top = table_top + outer_top_border + g + cell_top_border + top_margin + ...` (b4 S=100: 600+4.167+83.333+4.167 → baseline 769; cell-borders-only with no table border: 600+0+83.333+4.167 → 765; no borders: 600+0+83.333+0 → 761). Horizontal for cell k (equal columns n): `text_left = table_left + g + cell_left_border + half_cell_left_border + margin_left + k·(col − g/n)` (b4/n=2 S=100: 600+83.333+4.167+2.083+45=734.58→735 for k=0, pitch `1083.33−41.67=1041.67` → B 1776; n=3 pitch 1055.56 → 735,1790,2846; borders nil dims by border terms → 728,1770). Outer left border thickness did **not** shift horizontal text (table border nil vs single4 both gave 735 with cell borders 4), unlike vertical top border.
- **S=0 explicit** (`<w:tblCellSpacing w:w="0"/>`): Word still uses the spaced-cell drawing model (separate table frame and cell border boxes touching, doubled-looking lines) and shifts text by about half a border thickness horizontally/vertically (+2,+4 dots for border 4). It is not identical to omitting the element; treat `w=0` as outside the clean rule for now.
- **Borders/shading with spacing.** Outer table border is one frame; each cell border is its own box drawn around its cell (rects at S=100 border4: outer 600..604 frame, cell0 box x686..1644/y688..791, cell1 x1727..2685). Shading without borders at S=100 is drawn as a fill at the cell box (`683..1642 × 683..779`) plus a second identical-colour fill at the content area (`728..1597`); edges studied in Q3.
- **Unequal fixed columns** with spacing redistribute widths (cols 1800/3400 at S=100 became cell boxes ~667 and ~1249 dots wide, text pitch 750 for the first column); not reduced to a rule here (brief says leave column widths aside). `tcCellSpacing` in `tcPr` was ignored. Vertical alignment with spacing not tested.

## Q6. Rows across pages, repeated headers, space around tables

Tested on Letter with shortened text areas (area = page height − top/bottom margins, 238–1500 twips text area), 1–2 columns, borders 4/8 or nil, margins 0/100/200, exact/atLeast rows, and a trailing empty body paragraph (which can add a blank last page).
- **Row splitting.** A row whose lines exceed the page splits **between lines** (also between wrapped lines of one paragraph; 80-word paragraph split 4 lines/page). Each page fragment is laid out as its own mini-row: it repeats the row's **top border, top margin, bottom margin and bottom border**, and its lines start at the page top with the same baseline as row 1 of a page (e.g. border 4/margins 0 fragments: lines at 682, 778, 874…; borders 600..604 top and 892..896 bottom after 3 lines). A fragment of `n` lines occupies `cell_top_border + top_margin + n·line_boxes + bottom_margin + bottom_border` dots. This is also the pagination fit test: border 4/margins 0 Arial 10: 3-line fragment is 4.1667+3·95.8252+4.1667 = 295.809 dots = 709.94 twips → fits an area of 710 twips, not 708; 2-line fits 708 (2 lines = 200 twips + borders). Exact rows do **not** split (Q2): `exact 1000` with 6 lines stayed on page 0 even though its 416.7-dot height exceeded the 400-dot text area, drawing all lines clipped and overflowing.
- **`cantSplit`.** If the row fits a full page but not the space left, it moves whole to the next page (`cant4_move`: 4-line row height 387.47 dots moved after 1-line row with area 458.3 dots). If the row is taller than a full page, `cantSplit` is ignored and the row splits normally (`cant10_area400`: 10-line cantSplit row split 4+4+2 lines on 3 pages). A one-line row that does not fit still stays on the current page and overflows (one_238: area 99.17 dots < fragment 104.17).
- **Repeated header rows (`w:tblHeader`).** Header rows repeat at the top of each page the table continues on, with their full geometry (top border/margins, height, borders) at the page's text top. Multiple consecutive header rows repeat in order (`header2_body_area400`). A row split across a page break continues **after** the repeated header(s) (`header_body_area450`, `header_body_area300`, `header_mar` with borders 8/margins 100). The repeated header consumes page height when deciding how many lines fit (`header_split_body6`: area 395.8 dots, header 100 + 3 lines fragment 291.6 = 391.6 fits, 4 lines would not). If the header plus at least one line of body cannot fit on the page, Word omits the repeated header that page (header + 4-line cantSplit row > area → row moved alone, no header; header+1-line row with area 162.5 dots → header dropped, one body line per page; a 4-line header row that alone fits but whose next row doesn't → header omitted on page 2).
- **Space around tables.** A preceding paragraph's line box and full space-after push the table down (no collapse with any table property); `PRE` with after 300 twips gave table top border at 870.8 dots, exactly after line height + 125 dots. A following paragraph starts after the table's **bottom border outer edge** plus its full space-before (`POST` before 240 twips: 100 dots after bottom border). An empty paragraph before a table simply takes its line height and the table follows immediately. Consecutive tables without a paragraph between them join with a shared boundary (borders at 700..704 for two 1-line rows; treated like one table in the PDF).
- **Not tested:** vMerge across page breaks; paragraph spacing inside a split row (space before/after at fragment boundaries); tables starting mid-page then continuing with a header (header repeat on later pages only here); table borders/shading interaction at page fragments beyond uniform single borders; keep-with-next inside/around tables; floating tables; RTL.

## Q3. Borders, conflicts and shading

Measurements: `q1c.py`, `q1d.py`, `q1e.py`, `q1f.py`, `q1g.py`, `q3conf.py`, `q3b.py`, `q3c.py`, `q3d.py`, `q3e.py`, `q3f.py`.
- **Layout width of a border** (`w:sz=S` eighths pt): `base = floor(2.5·S)` twips (odd S drops 0.5 twip); single/thick/dotted/dashed/dotDash/dotDotDash/dashSmallGap=base; double=3·base; triple=5·base; thinThickSmallGap=base+30; thinThickMediumGap=2·base; thinThickLargeGap=base+45; thinThickThinSmallGap=base+60; thinThickThinMediumGap=3·base; thinThickThinLargeGap=2·base+60; wave max(60,2.5·base), doubleWave max(105,3.5·base) (waves only at S=3,5,7,12). Layout row/height uses snap(twips/2.4) dots; drawing uses whole dots.
- **Solid border drawing.** A table/cell border of printed thickness `t` dots is filled as strips on the strip *right of* vertical grid lines and *below* horizontal grid lines. For a uniform single border the union is: horizontal strips span the full table width at every horizontal grid line (top, row boundaries, bottom), and vertical strips fill the gaps between consecutive horizontal strips. Word emits the strips split at crossings (e.g. single 4 dots at 2 cols: top = 600..604,604..1683,1683..1687,1687..2767,2767..2771; vertical left = 604..700 etc.). Printed thickness is `max(1, floor(layout_dots))` for single borders (S=1..20: 1,2,2,4,5,...,20; S=24→25). The outer table rectangle is nominal width×height, with top/left strips inside nominal and right/bottom strips extending outward by `t`: painted bbox `[left, top, left+W+t, top+H+t]`.
- **Cell borders vs table borders** for full borders draw identically (cell `tcBorders` single4 all sides = table single4 all sides, same rects and text positions). Cell borders with only one side set are drawn centred on the cell boundary in conflict tests (`x1681..1685` around grid line 1683.33, thickness4); a winning table/cell border with full box uses the strip rule.
- **Conflicts** are resolved per cell-edge (column of a horizontal boundary, row of a vertical boundary), not row-wide. Nil/absent = width 0 and loses to any non-nil. Wider wins when comparing the same family; for equal-width styles the style matters (single > dashed > dotted; thick > single; double > single, triple > double, thinThickSmallGap > double). Width still beats style for simple styles (single24 beats double4; single24 beats thick24? thick24 beat single4; double4 beat single8). `thinThickSmallGap4` beat `single24` (40 vs 60 twips) but lost to `single96` (240) and `triple12` (150); `double4` beat `single4` (equal 30 twips) and lost to `single16`/`single24`; `single` beat `dashed`/`dotted` even when dashed was wider; `thick` beat `single` at equal width. So width, style and compound-style exceptions are not fully reduced to one ordering (see q3d/q3e/q3f and q3f results). Within equal width same style, colour decides: observed total order for 8 primaries is `black < red < blue < magenta < green < yellow < cyan < white` (lower wins), and dark-green (0,1,0) beats red/blue; weights `R + 2B + 4G` ascending match every tested pair (B=2 vs G=1: 2·2 vs4 tie goes to blue; need more arbitrary-colour checks).
- **Dotted/dashed.** They are stroked lines, not filled rectangles: PDF `lineWidth = printed thickness` pt (e.g. S=12 → 1.44 pt), line cap round (`1 j`), dash arrays: dotted `[w w] 0 d`, dashed `[3w w] 0 d`, dashSmallGap etc. `S=12` dotted/dashed/layout rows behave like single S=12 for row height. Colour/priority still uses the same conflict rules; `dashed4` won over `dotted4` (red dashed stroke). Exact dash phase/end clipping was not reduced to a formula beyond `0 d` starting at the edge; vertical lines go from top to bottom of the edge, horizontal lines across the cell width. Waves (`wave`, `doubleWave`) are drawn as many small filled/transformed tiles (`cm`/`re`) with complex geometry; not modelled.
- **Shading.** A shaded cell draws **two** fills, before all borders (borders painted over/next to them): (1) the cell box interior = cell rectangle inset on each side by that side's resolved border thickness (e.g. no borders table top600: rect 600..1683 × 600..696 for row height95.825; with table single4: 604..1683 × 604..700; with single8: 608..1683 × 608..704; with cell margins only full rect still cell box interior), and (2) the content box = (1) inset by the cell's left/right/top/bottom margins (x 645..1638 at margin108=45 dots, 683..1600 at margin200=83.33 dots; y content height only, e.g. 683..779 with 200 top margin). If the two rectangles coincide (margins 0) only one fill is emitted. With cell spacing the fills are the cell box (x683..1642×683..779 at S=100, no borders) and its content box (728..1597); outer table border is drawn separately. Adjacent shaded cells fill their own boxes up to the shared boundary (red ends at1683, blue starts1683, no gap/overlap in dots).
- **What was not tested/solved:** wave/doubleWave rendering; exact cross-style conflict precedence across all 20 styles; dotted/dashed exact dash phase at row/page splits and corners; shading with non-uniform border conflicts; border colours other than the tested RGB pairs; gradients/patterns (only solid `w:shd w:val="clear" w:fill="RRGGBB"` tested); RTL/rotated text; nested tables; floating tables.

### Junction squares where a vertical meets a horizontal strip

Word prints a junction square in the horizontal strip at every equal single vertical that meets it, even where the row below has no vertical of its own (a merged cell or a missing side): the vertical and its square are one run through the strip. In `41de24930213`, `bf14c9b05261` and `b37d9a4ee66c` those runs are 0.48 pt (four dots) longer than the row, at exactly the boundaries missing below. Unequal strokes are not this rule: in `tdf116801` (sides sz=2, bottom sz=4) and `tdf132898_missingBorder` (sides sz=6, bottom sz=4) the inside sides end at the strip's top edge but the right outside side runs through it, and stopping every side there made both documents worse, so that case is left as it was. Different colours at an equal junction, and a vertical below of a different size, were not checked.

### Equal single strokes at a page cut

At the closing and reopening borders of a collapsed table, equal-size single strokes join on the printer grid. The horizontal bar ends at the near edge of each vertical strip. At the outside corners, paint the strip's width for the height of the horizontal bar, first in the strip's colour, then in the horizontal colour. At an inside seam between matching horizontal bars, paint that junction once in the horizontal colour. This belongs to the cut's ink and does not add room for fitting rows.

The lab's `page-cut` and `page-cut-swap` sets confirm 120 opening and 120 closing junctions in Word, including cuts between rows and inside a row, modes 11, 14 and 15, one and two columns, and both colour orders. For example, `page-cut-15-between-4-4-2` reopens on page 2 at dots 590–594: the two passes are at x=600–604 and x=3100–3104, with the single inside pass at x=1850–1854. Unequal strokes, conflicting horizontal colours at an inside seam and patterned strokes are outside this rule.

## Questions

1. Automatic row height and cell baselines (above).
2. Minimum and exact row heights (above).
3. Border drawing, space, conflicts, shading edges.
4. Vertical alignment in cells.
5. Cells merged down.
6. Rows across pages: splitting, row not split, header rows, space around tables.
7. Cell spacing.

## To test

- Q2 `trHeight` atLeast/exact with margins/borders/multi-line; what exact excludes.
- Q3 drawing geometry/raster rounding of all styles, conflicts by width/style/colour, border ownership at internal boundaries (the Q1 blind edge), cell shading rectangles, old modes x positions.
- Q4 vAlign top/center/bottom with automatic/exact rows and per-cell margins.
- Q5 vMerge extra height distribution.
- Q6 page splits, cantSplit, tblHeader repeat, table spacing.
- Q7 tblCellSpacing.
