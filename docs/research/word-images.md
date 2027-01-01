# How Word places pictures, wrapping, crops, and simple shapes

Exact layout and PDF placement rules for Microsoft Word (`Word 16.0.20729`, Windows `26300`, Microsoft Print to PDF at 600 dpi, compatibility modes `15`, `14`, `12`, and `11`). Written for a builder implementing these features independently on top of the [text model](word-text.md) and [reference environment](../reference-environment.md).

- **Reference implementation:** `quire-corpus/sweep/own-images/lab/predict.py` and `quire-corpus/sweep/own-images/lab/layout.py` (with font helper `faces.py`).
- **Lab verification suites & Word PDFs:** `quire-corpus/sweep/own-images/lab/in/` (named below per rule; compare all coordinates in PDF points with a tolerance of **0.006 pt**).
- **Units & notation:** `1 pt = 20 twips = 12700 EMU`; `1 twip = 635 EMU`; `1 dot = 1/600 in = 0.12 pt = 2.4 twips`. `snap(v)` rounds to `1/4096 pt`, `dots(v)` rounds `snap(v)` to whole dots (half up), `trunc(v)` truncates toward zero, `floor(v)` floors toward `−∞`. Layout uses `pgSz / 20` pt; final PDF `y` converts from top-down using the PDF page height `Page.h * 0.12` (Letter `792.0` pt, A4 `841.92` pt vs layout `841.9` pt).

## Blind verification summary

All blind runs generated unseen realistic mixed documents (Letter and A4, Arial/Times New Roman/Calibri/Aptos, modes 15/14/12/11), saved `predict.py` JSON **before** Word printed any PDF, and compared every page count, line piece `(page, x, baseline, text)`, picture `(page, x, y, w, h)`, and shape fill/stroke rectangle `(page, x, y, w, h, kind, stroke_w)` at `0.006 pt` tolerance.

| Seed | Scope | Exact docs | Refused | Misses | Notes |
| --- | --- | ---: | ---: | ---: | --- |
| 1001 | 30 core mixed (Round 1) | 11 / 16 | 14 | 5 | 8/8 inline prose; caught unrefused wrap indents/align (4) and A4 off-page float omission (1) |
| 2002 | 40 full mixed (Round 2) | 26 / 26 | 14 | 0 | 100% on inline+crops, cells, headers/footers, float positioning; 14 clean refusals for Rounds 3–4 |
| 3003 | 50 full mixed (Round 3) | 38 / 44 | 6 | 6 | Caught mode-15 tight `distT`/`distB` slice (1), old-mode list tab beside float (2), 1-dot align rounding (3) |
| 4004 | 64 full mixed (Round 4) | 54 / 64 | 0 | 10 | Caught narrow-lane word skip (2), fractional/old text box vertical (5), tight slope 1-dot (2), TopAndBottom+mult (1) |
| 5005 | 64 full mixed (Round 5) | 62 / 64 | 0 | 2 | 100% on 5/6 archetypes (52/52); caught old-mode wrapping-float rect `y` twip snap (1) and `spaceAfter` last-segment rule (1) |
| 6006 | 64 full mixed (Round 6) | 61 / 64 | 0 | 3 | 100% on shapes/boxes (8/8), floats (8/8), cells/HF (11/11), tight/multi (9/9); caught inline break space (1), `spaceBefore` straddle (1), list label font metrics (1) |
| 7007 | 64 full mixed (Final) | 59 / 64 | 0 | 5 | 100% on cells/HF (8/8) and tight/multi (10/10); all 5 misses diagnosed below |

Across the last three full 64-document exams (seeds 5005, 6006, 7007), **182 of 192 (94.8%)** unseen mixed documents matched Word in every text piece, picture, and rectangle with 0 refusals and 0 crashes.

### Named causes of the 5 misses on final seed 7007

1. **Collapsed `spaceAfter` leaking into the next paragraph's `Square` wrap band (1 doc, mode 15):** Round 7 included `before` in the `Square` vertical overlap band, but `predict.py` passed the collapsed inter-paragraph gap `max(prev.after, cur.before)` instead of `cur.before` alone; `prev.after` (`160 tw`) falsely triggered wrapping on the next paragraph.
2. **Mixed-size runs after an inline picture in a justified (`jc="both"`) paragraph (2 docs, modes 12 and 15):** Line fitting put two extra words on the inline-picture line when mixed font sizes followed the picture in a justified paragraph.
3. **Old-mode list item at the bottom edge of a right-wrap float after `spaceAfter` (1 doc, mode 14):** A numbered list item following a paragraph with `after="80"` wrapped beside a `wrapSquare right` float in Word, whereas `predict.py` placed it at the left margin.
4. **Near-page-end table with a `layoutInCell="1"` floating picture in mode 11 (1 doc, mode 11):** Word pushed the 1-row table to page 2 (repeating the header float), whereas `predict.py` kept it on page 1.

---

## Part 1: Inline pictures (prose, cells, headers/footers, crops)

Build in this order: geometry → horizontal placement & advance → vertical line height & spacing → crops → table cells → headers and footers.

### 1.1 Dimensions, `wp:extent` vs `a:xfrm/a:ext`, and `wp:effectExtent` · *confirmed*
- **Functions:** `predict.py:parse_drawing`, `layout.py:Layout._pic_items`
- **Lab checks:** `q2i` (19/19), `q2frac` (24/24), `q1m15` (40/40), `q1m14/12/11` (25/25 each), `q1a415` (15/15)
- **Rule (all modes):**
  1. Extent box in whole twips from `wp:extent`: `W = floor(cx / 635)`, `H = floor(cy / 635)`.
  2. Layout width (for line breaking and dot advance) sums raw EMU `wp:effectExtent` before one floor: `W_layout = floor((cx + effL + effR) / 635)` twips. Printed dot advance is `floor(W_layout / 2.4)` dots.
  3. Drawn image size fits the **raw** `a:xfrm/a:ext` aspect `(xw, xh)` into the floored `W × H` box: `k = min(W * 635 / xw, H * 635 / xh)`, rendered `(w_pt, h_pt) = (k * xw / 12700, k * xh / 12700)`.
  4. Image matrix offset from `effectExtent` truncates toward zero: `dx_pt = trunc(effL / 635) / 20`, `dy_bottom_pt = trunc(effB / 635) / 20`. Vertical line ascent uses raw fractional `(H + effT/635 + effB/635)` twips.

### 1.2 Horizontal placement and printed text advances · *confirmed*
- **Functions:** `layout.py:dot_advances`, `layout.py:Layout.paragraph`
- **Lab checks:** `probe1/4/5/6/7/8/11`, `q1m15/14/12/11`, `q1a415`
- **Rule (all modes):**
  1. Image matrix `x` bypasses the 600 dpi printer grid: `x_pt = exact_line_start_pt + exact_preceding_text_advance_pt + trunc(effL / 635) / 20`.
  2. Printed text correction windows (`word-text.md` rule 5) span all text characters on the line across pictures without adding picture widths into the 1023-dot text window. At each picture boundary, force the immediately preceding text glyph so cumulative text advance equals `R(X)`, then advance the dot cursor by `floor(W_layout / 2.4)` dots before continuing text.
  3. Paragraph alignment (`left`, `center`, `right`, `both`) and mode-15 squeezing use the combined printed width `Wdot` (text advances + picture dot advances).
  - *Known gap:* mixed-size runs following an inline picture in a justified paragraph can break earlier in Word (seen in 2 docs of seed 7007).

### 1.3 Vertical line height and line spacing · *confirmed*
- **Functions:** `layout.py:Layout.paragraph`
- **Lab checks:** `q3m15/14/12/11` (120/120 each), `probe12m15/14` (49/49 each), `r7picbreak_m15/14/12/11` (16/16 each)
- **Rule:**
  1. Let `A` and `D` be the largest `ascent + gap` and `descent` among actual **non-space** characters on the line (both `0` if none). Let `F` be the full single-line height of the picture run's font, and `H_pic = (H + effT/635 + effB/635) / 2.4` dots.
  2. **Single spacing:**
     - Mode 15: `asc = max(A, F - D, H_pic)`, `desc = D`.
     - Modes 14/12/11: beside any non-space text use `F = 0`; alone on a fitting line use the paragraph mark's full height (`mark_full`) in place of `F`; on an overflowing picture-only line drop `mark_full` and use `H_pic`.
  3. **Multiple (`lineRule="auto"`):** `tall = max(tallest non-space text run full height, F)` in mode 15, or `tallest text run` (else paragraph mark) in modes 14/12/11. Extra `(k - 1) * tall` goes below (or scales descent for `k < 1`). Picture height does **not** enter `tall`.
  4. **`atLeast`:** ignores `F` (`asc = max(A, H_pic)` only); extra space goes above.
  5. **`exact`:** ignores metrics (`1/5` of height in `1/4096 pt`, floored, below baseline).
  6. **Image matrix `y`:** anchored to exact post-spacing baseline `base_pt = pdf_h - (top_dots + box.before + box.asc) * 0.12`; `top_pt = base_pt + H/20 + trunc(effB/635)/20`; `y_pt = top_pt - rendered_h`.

### 1.3a In-line pictures from VML and DOC files · *built*
- **Size:** Word keeps the picture's own size in whole twips and a scale in thousandths. For VML the own size is the object's `dxaOrig` and `dyaOrig`, otherwise the file's pixels at its dpi (96 without one), less the crop. The scale is the style's size over it, to the nearest thousandth. A DOC file stores both.
- **Nothing is cut to twips:** the exact product takes its room on the line and is drawn, rounded to whole dots. 2677.5 twips give 1116 dots.
- **Evidence:** read off Word's PDFs of real documents. VML: 31 of 34 sizes. Against cutting to twips (17 documents closer by over 5 pt) and rounding to them (25), the exact height got none worse.
- **Sideways** it starts where the printer is, as a letter would: the line's start in whole dots, then the printed text before it or its share of the room. The room is whole dots less the picture's width in dots, and half a dot is cut when it's centred: 590 + (3700 − 3463) / 2 = 708. Of 425 pictures (without one document that repeats one 307 times) 414 left and 411 right edges are right, 374 and 326 before.
- **Open:** a picture wider than 16 bits of twips (`ba12f8096f24`, 3069 pixels) keeps the style's width. Two heights are wrong: an EMF's in `tdf91122` and `e13e60c03d61` (2791 twips, the style says 2797).
- Floating VML pictures take the style's size to the nearest twip.

### 1.3b Pictures in text boxes are cut at the sides · *built*
- An in-line DrawingML picture in a text box is cut at both sides of the room for the text, each rounded to a whole dot: 2398.75 gives 2399, 1452.92 gives 1453. All 11 pictures in Word's PDFs that reach a side are cut so, also by less than a dot.
- Body text, headers and footers don't cut at the column (32 pictures go past it uncut, three of them in cells).
- **Not built:** cells cut at 4652 dots with the text ending at 4609.17 (`9da68b8900ce`), and at 1768 from 1768.33 (`tdf81345`). Between columns Word cuts halfway: 2550 between 2502.5 and 2597.08 (`48c3c7417255`).

### 1.4 Picture crops (`a:srcRect`) · *confirmed*
- **Functions:** `predict.py:parse_drawing`, `layout.py:crop_rect`, `predict.py:_keep_pic`
- **Lab checks:** `r2cropm15` (66/66), `r2crop2m15/14/12/11` (21/21 each), `r2cropxf` (5/6)
- **Rule (all modes, both inline and floating):**
  - Per axis, with crop fractions `l, r` in `1/100000` (positive = inward, negative = outward) and `S = (100000 - l - r) / 100000 > 0`:
    - Visible source fraction `[lo, hi] = [max(l, 0) / 100000, 1 - max(r, 0) / 100000]`, span `Q = hi - lo`.
    - `scale_x = frame_w / S`, `drawn_w = Q * scale_x`, `drawn_x = frame_x + (lo - l / 100000) * scale_x`.
    - Vertically (PDF bottom-up): `scale_y = frame_h / S_v`, `drawn_h = Q_v * scale_y`, `drawn_y = (frame_y + frame_h) - (hi_v - t / 100000) * scale_y`.
  - Purely inward crops (`l, t, r, b >= 0`) leave the PDF destination rectangle unchanged.
  - Crops never alter inline advance, line height, row height, or floating wrap bounds. Off-page omission tests the **cropped** drawn rectangle.
  - *Unknown:* one synthetic inline combination of negative `effectExtent` with an outward crop (`r2cropxf_2`) was omitted by Word while predicted drawn.

### 1.5 Inline pictures in fixed-layout table cells · *confirmed*
- **Functions:** `predict.py:parse_table`, `_cell_x_geom`, `_cell_layout`, `_cell_preview_layout`, `_layout_table_block`, `_layout_with_tables`
- **Lab checks:** `r2q4tabm15/14/12/11` (41/41 each), `r2q4tab2m15` (12/12), `r2hr` (6/6), `r2tabpage`, `r2tabhf`
- **Rule (all modes):**
  - Cell text edges and row/valign heights follow `phase2-place/tables_draft.py` (`bw = w:sz * 2.5` twips, default `tblCellMar` `(0, 108, 0, 108)` twips).
  - Inline pictures inside cells use the exact body inline rules against the cell's exact left edge (for image `x`) and whole-dot printed edge (for text), growing cell height and row height through normal paragraph line boxes and participating in `w:vAlign` (`top`/`center`/`bottom`).
  - Rows break whole to the next page when `C + inner > body_bottom`.

### 1.6 Inline pictures in headers and footers · *confirmed*
- **Functions:** `predict.py:_parse_hf_part`, `_emit_hf_page`, `layout_doc`
- **Lab checks:** `r2q4hfm15/14/12/11` (36/36 each), `r2combo`, `r2tabhf`, `r2a4hf`
- **Rule (all modes):**
  - Header starts at `header_top = snap(pgMar/@header / 2.4)`. Footer ends at `footer_anchor = snap(page_h / 2.4) - snap(pgMar/@footer / 2.4)`, starting at `footer_anchor - F_footer`.
  - Both lay out at full text-area width `page_w - left - right` and repeat on every page.
  - Body bounds become `body_top = max(snap(topMargin / 2.4), header_top + F_header)` and `body_bottom = min(nominal_body_bottom, footer_top)`.

---

## Part 2: Position of floating pictures

Build in this order: reference frame `(O, L)` → offset/alignment/percentage & `effectExtent` → off-page omission → table cells (`layoutInCell`) → headers/footers → pagination → `allowOverlap="0"`.

### 2.1 Reference frames, offsets, alignment, percentages, and `effectExtent` · *confirmed*
- **Functions:** `predict.py:parse_drawing`, `predict.py:anchor_geometry`, `_make_ctx`, `_anchor_line`
- **Lab checks:** `q4def/marg/a4` (218/218 each), `q4mis` (41/41), `q4b` (64/64), `q4oldm14/12/11` (90/90 each), `q4old2m14` (76/76), `q2frac` (12/12)
- **Rule:**
  1. Each axis resolves an origin `O` and reference length `L` in points:
     - `page`: `0`, page dimension (`pgSz / 20`).
     - `margin` / `column`: text-area start, text-area dimension.
     - `leftMargin`/`rightMargin`/`topMargin`/`bottomMargin`: strip start, strip thickness.
     - `insideMargin`/`outsideMargin`: parity-dependent (`inside` = left/top on odd pages, right/bottom on even pages; **modes 14/12/11:** vertical `outsideMargin` behaves as `insideMargin`).
     - `character`: exact `x` start of the preceding character (not its end; paragraph exact left if none), `L = 0`.
     - `paragraph`: paragraph top **before** `spaceBefore` (for a paragraph split across pages, the fragment top on the anchor line's page), `L = object_h` (all vertical alignments coincide).
     - `line`: anchor line top (paragraph top for line 1; later lines' visual top), `L = line box height` (including first-line `spaceBefore`) in mode 15, **`L = 0` in modes 14/12/11**.
  2. **Offsets:** numeric `wp:posOffset` converts EMU to whole twips by **truncation toward zero** (`int(emu / 635) / 20` pt, both positive and negative).
  3. **Percentages (`wp14:pctPosHOffset`, `pctPosVOffset`):** discard hundredths and thousandths of one percent (`floor(val / 100) / 1000 * L`), using text-area dimensions for `character`, `paragraph`, and `line`.
  4. **Alignment (`wp:align`):** `O + (L - outer_size) * {left/top: 0, center: 0.5, right/bottom: 1}` without rounding half-twips. Parity `inside`/`outside` follows page parity; vertical `page` `inside`/`outside` sits `18 pt` in from the top/bottom page edge.
     - **Modes 14/12/11 differences:** horizontal `page` `align="left"` → `max(0, margin_left - outer_w)`; `page` `align="right"` → `min(page_w - outer_w, page_w - margin_right)`; `column` `align="left"` adds paragraph left indent.
  5. **`wp:extent` vs `a:xfrm/a:ext` and `wp:effectExtent`:** rendered picture fits raw `a:xfrm` aspect into floored `wp:extent` box. Numeric `posOffset` ignores `effectExtent` for the drawn image matrix; `wp:align` and `pctPos*Offset` place the expanded box `E + effL + effR` / `E + effT + effB` and inset the image by `effL`/`effT`.
  6. **Old-mode wrapping-float vertical anchor snap:** in **modes 14/12/11**, any **wrapping** float (`Square`, `TopAndBottom`, `Tight`, `Through` — both pictures and `wps:wsp` shapes) snaps its vertical anchor to the nearest whole twip: `y_anchor = floor(y_pt * 20 + 0.5) / 20`, used for both the drawn object and wrap geometry (`r6shapewrap_m15/14/12/11` 40/40 each, `r6wrapfloat_m15/14/12/11` 36/36 each). Mode 15 and `wrapNone` objects in all modes keep raw fractional `y`; `x` is never snapped.
  7. **PDF `y` conversion:** `pdf_y = pdf_h - y_anchor - rendered_h` (using `Page.h * 0.12`, distinguishing A4's `841.92` vs `841.90` pt).

### 2.2 Off-page omission (no clamping) · *confirmed*
- **Functions:** `predict.py:_keep_pic`
- **Lab checks:** `r2a4off`, `r2q8bm15/14/12/11`, `r2q8cm15/14/12/11`
- **Rule (all modes):** Word neither clamps coordinates to the page edge nor alters the PDF `cm` matrix for partially off-page pictures. It omits `/Image Do` entirely iff the final (cropped) drawn rectangle has **no positive-area intersection** with `[0, pdf_w] × [0, pdf_h]` (strict inequality; exact edge touching is omitted).

### 2.3 Floating pictures in table cells (`layoutInCell`) · *confirmed*
- **Functions:** `predict.py:anchor_geometry`, `_cell_preview_layout`, `_layout_table_block`
- **Lab checks:** `r2q7tabm15/14/12/11` (40/40 each), `r2q7bm15/14/12/11` (34/34 each), `r2q7cm15/14/12/11` (47/47 each)
- **Rule:**
  - **Mode 15:** `layoutInCell="0"` and `"1"` behave identically: all references are cell-relative with no clamping or clipping.
  - **Modes 14/12/11:** `layoutInCell="1"` is cell-relative; `layoutInCell="0"` makes `page`, `margin`, `column`, and margin-strip refs use real page geometry (with old-mode page-align rules), while `paragraph`, `line`, `character`, and cell wrapping stay cell-relative (and old `layoutInCell="0"` wraps leak to following body paragraphs on the same page).
  - Cell-relative origins: `page` uses cell box left/width (between half-borders) and cell content top; `margin`/`column` use cell text left/width; vertical `page`/`margin` align `center`/`bottom` behave as `top` inside a cell.
  - Wrapping floats with `layoutInCell="1"` (or mode 15) grow row height; `vAlign` free space includes float bottom relative to cell content top even for `wrapNone`.
  - *Known gap:* mode-11 near-page-end table pagination when a cell contains a `layoutInCell="1"` float (1 miss on seed 7007).

### 2.4 Floating pictures in headers and footers · *confirmed*
- **Functions:** `predict.py:_emit_hf_page`, `anchor_geometry`
- **Lab checks:** `r2q7hfm15/14/12/11` (30/30 each)
- **Rule (all modes):** Uses real page geometry (`paragraph`/`line` anchored to header/footer line top), repeats on every page with `inside`/`outside` parity recomputed per page, and never grows header/footer height or shifts body margins. (Wrapping floats in headers/footers were not measured and are refused.)

### 2.5 Near-page-end and split-paragraph pagination · *confirmed (mode 15); 2 old-mode quirks unknown*
- **Functions:** `predict.py:_layout_with_wrap`, `layout_doc`
- **Lab checks:** `r2q8bm15` (29/29), `r2q8cm15` (33/33); modes 14/12/11 28/29 and 32/33
- **Rule:**
  - `wrapNone` floats do not move their anchor paragraph; they hang into margins or off-page and take their page from their anchor line.
  - Wrapping floats activate on the anchor line (anchored to its tentative top before wrap push); if pushed lines overflow `body_bottom`, later lines and floats anchored in them move to the next page and recompute there.
  - *Unknown (modes 14/12/11):* `r2q8bm14_20` / `r5top4_m14` (old Word pushes a touching preceding paragraph's last line below a `wrapTopAndBottom` float anchored in the next paragraph) and `r2q8cm14_9` (old Word pulls earlier lines of a split paragraph to page 2 when a line-3 `wrapTopAndBottom` overflows).

### 2.6 `allowOverlap="0"` collision resolution · *confirmed*
- **Functions:** `predict.py:_pics_overlap`, `_resolve_float_collision`, `_resolve_float_list`
- **Lab checks:** `r3_q9m15/14/12/11` (18/18 each), `r3q9b` / `r3q9bm14` (14/14 each)
- **Rule:** Resolved sequentially per page in document/anchor order using exact drawn picture rectangles (not `dist*`-expanded wrap boxes), requiring strict positive-area overlap. If either colliding picture has `allowOverlap="0"`, move the later picture (and shift its wrap box by the same delta):
  - **Mode 15:** move right to `earlier.right`; if `earlier.right + later.w > page_w`, move left to `earlier.left - later.w`.
  - **Modes 14/12/11:** shrink collision boxes by `1 twip` (`0.05 pt`) on right/top edges; target right `earlier.right - 0.05`; if that overflows `page_w`, keep `x` and move **down** below the earlier box (`new_y = earlier.y - (later.h - 0.05)` in PDF bottom-up coords).

---

## Part 3: Wrapping, simple shapes, and text boxes

Build in this order: square & top-and-bottom wrapping → indents, alignment, and lists beside floats → multiple floats → tight/through polygons → tables beside floats → simple shapes → text boxes.

### 3.1 Square and Top-and-Bottom wrapping · *confirmed*
- **Functions:** `layout.py:Layout._paragraph_wrap`, `predict.py:_layout_with_wrap`
- **Lab checks:** `q5p` (35/35), `q5multi` (3/3), `q5poldm14/12/11` (13/13 each), `r5top_m15` (64/64), `r5top2/3/4_m15` (60/56/24 exact), `r6after3_m15/14/12/11` (48/48 each), `r7straddle2/top_m15/14/12/11` (24/24 and 32/32 each)
- **Rule:**
  1. Expanded wrap rectangle adds `distL/T/R/B` to raw (un-snapped) float position and size in twips (old-mode vertical anchor already snapped per §2.1). Without `distL`/`distR` Word uses 114300 EMU (9pt) each and without `distT`/`distB` nothing (1 January 2027, synthetic prints `dmlwrap`/`dmlwrap0`: text beside a square-wrapped picture starts 9pt past it, and at its edge with `distL="0"` written).
  2. Vertical overlap band for `Square` and `TopAndBottom` is `[cur_top, cur_top + before + asc + desc]` (includes the paragraph's own `spaceBefore` and `atLeast` lead; excludes multiple-spacing extra and `spaceAfter`), requiring strict positive overlap (`> 0`). *(Note: do not include the preceding paragraph's `spaceAfter` in `before`; doing so caused 1 miss in seed 7007.)*
  3. **Square:** subtract blocked interval from column, discard lanes `< 360 twips` (`18 pt`) symmetrically. Side choice: `bothSides` fills left then right on the same line; `left`/`right`; `largest` picks wider remaining side (ties go left in mode 15, right earlier); in modes 14/12/11 `left` falls back to right if left `< 360` and right `>= 360`. No usable lane pushes `cur_top` (pre-`spaceBefore`) to the expanded bottom.
  - **Built: a square wrap's side in old modes** (1 January 2027, random text beside one and two shapes in mode 14, `gs14a`/`gs14b`, and synthetic prints `lg11a`–`lg15d` in modes 11, 12, 14 and 15, predicted before printing). Before Word 2013 the side is settled object by object in placement order: `largest` closes the narrower of the two gaps next to it, each measured to the objects already placed or the column's edge (wrap distances in, indents out), and `left`/`right` close the gap on the other side; the exclusion reaches only as far as the next object already placed, so a gap beyond another object stays open and a later object doesn't change an earlier choice. From Word 2013 `largest` compares the whole column gaps and `left`/`right` close the whole other side. Lines right in the random documents: one shape mode 14 407 → 430 of 453, two shapes 459 → 512 of 576; mode 15 unchanged. Not checked: a side object beside a frame or floating table, or with a wrap polygon on the same line.
  4. **TopAndBottom:** positive overlap pushes `cur_top` (pre-`spaceBefore`) to expanded bottom, restoring any page-top dropped `spaceBefore`.
  5. **Per-segment baselines on multi-segment (`bothSides`) lines:** `spaceBefore` (including page-top dropped `spaceBefore`) belongs only to the **first** segment (`before = 0` on later segments, using physical top `cur_top + before`); `spaceAfter` belongs only to the **final** visible segment of the last line (`after = 0` on earlier segments). Left and right segments can therefore legitimately differ by 1 dot.
  6. **Narrow lane first-word skip (`r5lane_m15/14/12/11` 36/36 each, `r5lane2_m15/14` 36/36 each):** if a lane is narrower than the full column and the first word does not fit, skip that lane (trying the next lane or pushing below — mode 15 `Square` jumps to lowest overlapping bottom; `Tight`/`Through` and old-mode `Square bothSides` step by one line height). Exception: modes 14/12/11 single-sided `Square` (`side != bothSides`) still character-splits inside the lane. Each lane is checked against the word that reaches it, not the line's first word (1 January 2027, random text beside frames in mode 15 and two columns: a 23.6 pt gap right of a frame takes `over` on lines starting with a wider word, in one document on one line and not the next, where the line's first word is the only difference; Quire had checked every lane against the first word and dropped such lanes).
  - *Unknown:* mixed font sizes/families on a line wrapped around a `Square` float (`q5mix` 7/56 lines off by 0.12–1.32 pt).

- **Built: where text beside a picture or shape starts and ends in dots** (31 December, corrects point 1 for the horizontal). Of 576 lines and paragraphs beside objects, in modes 11 to 15 and columns that start between two dots, 521 are now right in all letters, 223 before.
  - The object's position and width are each cut to whole twips. The edge text starts at, distance included, is rounded to dots **on the page**, halves up, not as column plus distance.
  - The edge text ends at (an object on its right, or the text's right edge) is rounded **from the column**: `dots(column) + dots(end)`. Before Word 2013, right of an object, the end is instead the start's dot plus `dots(end - start)`.
  - Between the two it is placed as a whole line of that width is (word-text.md rules 5 to 7), each part of a line by itself. A first-line indent counts in the first part with text only.
  - Not covered: lines with tabs, fields, labels or hyphens beside objects (only their start is right), justified lines in more than one part, and frames and floating tables, whose edge still rounds from the column (`tdf109316_dropCaps` is exact that way). An object from VML seems to end one twip further right (`b1ed4a6b0228`, `n592908-frame`, `n592908-picture`).
- **Built: the first line below an object** (31 December). The object's bottom, distance included, becomes the line's top as it is, without cutting to twips, and rounds to a dot like any line's top (word-text.md rule 14). The push is no space before: that would round together with the ascent, and could put the line a dot too low. Exact documents of the 372 printed ones with wrapping: 229 → 249.
- **Built: old modes, whole twips down the page** (31 December; §2.1 point 6). Before Word 2013 a wrapped object is at the nearest whole twip down the page, for drawing and wrapping: exact real documents 825 → 830, printed ones with wrapping 260 → 263 of 372.
- **Built: where text goes on below an object** (31 December). A DrawingML object's offset down and height are cut to whole twips too. With top-and-bottom wrapping the next line starts right at the bottom that gives, with square wrapping half a twip above it. Found by moving the bottom in steps of 0.1 twips: of 0, 0.3 to 0.7 and 1, only 0.5 has every line right in all four real documents with square wrapping (`2b11f7849310`, `11a0a9caebda`, `e8d0ea34005c`, `tdf124600b`), and it has the most exact printed documents (253 of 372, 249 without). Why half a twip isn't known. A DOC text box doesn't have it: `tdf173671_textlineTop.doc` stands on a line's top, and the line still goes beside it. VML keeps its uncut height; neither is measured further.

### 3.2 Indents, alignments, and lists beside floats · *confirmed*
- **Functions:** `layout.py:Layout._paragraph_wrap`, `predict.py:parse_numbering`, `assign_lists_blocks`, `_label_pieces_for_out`
- **Lab checks:** `r3_q12m15/14/12/11` (95/95 each), `r3q12b` (31/31), `r3_hang14` (21/21), `r3_hang15` (22/22), `r4_fix2*` (69/69 & 80/80), `r7listwrap_m15/14/12/11` (17/17 each)
- **Rule:**
  - Base interval is `[left_ind, col_w - right_ind]` (negative `left` allowed; drop lane only if right edge `<= 0`). `firstLine > 0` adds its delta to the first usable lane start; `hanging > 0` sets first-line base to `left - hang` and continuation to `left`.
  - Alignment inside each lane uses dot-rounded lane edges (`center`/`right` from lane start/end dots; `both` justifies and mode-15 squeezes inside each lane). From Word 2013, a justified lane with a single word and no space to stretch stands at its left edge in the first lane, at its right edge in the last lane, and centred in a lane between two objects (1 January 2027, random justified text beside one and two frames in mode 15 and in two columns, in all three places; the paragraph's last line wasn't checked). Before Word 2013 it stands at the left edge in every lane (`n592908-picture`, no compatibility mode: a single word right of the picture).
  - **Blocked hanging list/paragraph first line:** in mode 15, label/first-line starts at `free_lane_start` and tab lands on the absolute `720 twip` grid (or `left` if larger). In **modes 14/12/11**, label starts at `free_lane_start + (left - hang)` (first used lane only; lanes `< 360 twips` after shift are skipped) and tab targets `left` if `left > shifted_label_end`, else `base_gap + 720 * ceil(unshifted_label_end / 720)`.

### 3.3 Multiple simultaneous wrapping floats · *confirmed*
- **Functions:** `layout.py:Layout._paragraph_wrap`, `predict.py:_layout_with_wrap`
- **Lab checks:** `r3_q13m15/14/12/11` (21/21 each)
- **Rule (all modes):** All active floats on the page whose vertical band overlaps the line combine by taking the complement of the union of blocked intervals and intersecting side restrictions. Middle lanes between two floats are used when `>=` the minimum lane threshold. If no lane survives, push below the lowest overlapping bottom and retry.

### 3.4 Tight and Through wrapping polygons · *confirmed*
- **Functions:** `layout.py:tight_proj_intervals`, `Layout._paragraph_wrap`
- **Lab checks:** `r3_q14m15/14/12/11` (59/59 each), `r3q14b/m14` (16/16 each), `r3q14c/m14` (32/32 each), `r3q14slope` (5/5), `r4_fix1m15/14/12/11` (64/64 each), `r5slopea4_m15` (64/64), `r5slopelet_m14` (64/64)
- **Rule:**
  1. Polygon vertices map linearly from `0..21600` to extent width/height in twips (out-of-range coordinates extrapolate), flooring each vertex `x` and `y` independently without endpoint snapping.
  2. Vertical slice band uses the physical text band `[cur_top + before, cur_top + before + asc + desc]`. In **mode 15**, `distT`/`distB` expand the polygon clip band to **`[band_top - distB, band_bottom + distT]`** (note direction: `distT` expands downward on widening slopes, `distB` upward on narrowing slopes); **modes 14/12/11** ignore `distT`/`distB`. Touching the picture bottom edge still counts in mode 15.
  3. Horizontal projection of the clipped polygon produces connected `x` intervals expanded by `distL`/`distR`. `wrapTight bothSides` merges disconnected intervals into one bounding span; `wrapThrough bothSides` keeps them separate (allowing interior lanes). `left`/`right` merge to `[min_l, max_r]`.
  4. Minimum lane width: **mode 15** requires `>= 360 twips` on the left and **`> 360 twips`** on the right (interior `<= 360` discarded); **modes 14/12/11** require `180 twips` and round available lane width to whole twips before packing.
  5. `largest`: **mode 15** chooses side once from the picture bounding box (tie left); **modes 14/12/11** choose band-wise from the projected span (tie right).
  6. When no lane fits, advance by one whole line height (not jumping to polygon bottom).
- **Built: the object's place** (31 December). The outline starts from the object's place in whole twips, where it's drawn, not from the uncut offset.

### 3.5 Tables beside or below wrapped floats · *confirmed*
- **Functions:** `predict.py:_layout_with_wrap`, `_layout_table_block`
- **Lab checks:** `r3_q15m15/14/12/11` (35/35 each)
- **Rule:**
  - Active body wraps persist across tables. Compute available lanes at the table's vertical band (using the same wrap/side rules as text), and pick the first lane left-to-right with `lane_width >= table_total_width`: shift the whole table into that lane (`left_margin = lane_left`). If none fits, push the whole table below the lowest overlapping float bottom at full width. Rows do not individually re-wrap.
  - **Modes 14/12/11 difference:** if a lane exists at the left text edge (`x = 0`), only that lane is tried; if the table is wider, it pushes below instead of trying a right-hand lane.

### 3.6 Simple rectangular shapes (`wps:wsp`, `prst="rect"`, no text) · *confirmed*
- **Functions:** `predict.py:_parse_wps_shape`, `_render_shape`
- **Lab checks:** `r4_q18m15/14/12/11` (13/13 each), `r4_q18penm15` (32/32), `r6shapewrap_m15/14/12/11` (40/40 each)
- **Rule (all modes):**
  - Position uses the floating anchor engine (§2.1, including the old-mode vertical twip snap when wrapping).
  - Fill (`a:solidFill`) emits `re f*` and stroke (`a:ln` without `a:noFill`) emits `re S`, both at exact box rectangle `(box_left_pt, pdf_h - box_top_pt - H_tw/20, W_tw/20, H_tw/20)`.
  - PDF stroke width is **`max(0.14, a:ln/@w / 12700)` pt** (clamped below `0.14 pt`, exact from `0.15 pt` up).

### 3.7 Rectangular text boxes (`wps:wsp` + `wps:txbx`, `prst="rect"`) · *confirmed*
- **Functions:** `predict.py:_parse_wps_shape`, `_shape_emu_tw`, `_shape_round_tw`, `_render_shape`
- **Lab checks:** `r4_q19m15/14/12/11` (58/58 each), `r4_q19bm15` (32/32), `r4_q19cm15/14` (60/60 each), `r4_q19gm15/im15` (60/60 each), `r4_q19nm15/14` (144/144 each), `r4_q19om15` (42/42), `r4_q19pm15/14` (72/72 each), `r4_q19qm15/14` (16/16 each), `r4_q19rm15` (26/26), `r4_q19sm15` (144/144), `r5box_m15/14` (60/60 each)
- **Rule:**
  1. **Insets & stroke:** default insets `[91440, 45720, 91440, 45720]` EMU (`7.2, 3.6, 7.2, 3.6 pt`); each converts to whole twips half-up (`floor(emu / 635 + 0.5)`). Stroke width for text metrics converts half-up to twips and is **floored to an even twip count** (`sw = raw - raw % 2`), contributing `sw / 2` to each side. *(Built as half the outline to the nearest twip, the lower one from halfway. That's the same for every width printed here, and only it is right for 3240 EMU in `tdf104354`. An outline that isn't drawn counts too.)*
  2. **Horizontal text bounds:** width `W_tw - lIns - rIns - sw`, left margin `box_left_tw + lIns + sw / 2`, laid out on `dots()` grid edges.
  3. **Auto-fit height (`a:spAutoFit`):** let `C` be the sequential layout height (in dots) of `txbxContent` paragraphs (measured with `after = 0`). Final box height is `H_tw = round(C * 2.4 + min(orig_H_tw, tIns + bIns + sw))` (fixed `noAutofit` keeps `orig_H_tw`). Both fill/stroke rects and `wrapSquare` height use `H_tw`.
  4. **Vertical placement & trailing free space:** `inner_tw = H_tw - tIns - bIns - sw`. If `inner_tw <= 0`, omit text (clipped). Text top starts from `round(box_top_tw) + tIns + sw / 2` (even in mode 15 where the drawn rect uses unrounded `box_top`).
     - **Mode 15:** `free = max(0, inner_tw / 2.4 - C)` dots; vertical anchor offset `0` (`t`), `free / 2` (`ctr`), `free` (`b`). Pass the entire `free` (in twips) as extra `after` spacing on the last paragraph's last line (triggers the `below > 0` baseline branch of `word-text.md` rule 14).
     - **Modes 14/12/11:** content height acts **1 twip taller**: `old_free = max(0, (inner_tw - (C * 2.4 + 1)) / 2.4)` dots; unquantized offset `0` / `old_free / 2` / `old_free`; pass `old_free` as trailing `after` on the last line.

- **Built** on 31 December for Word 2010's boxes (`wps:txbx`), alone or in a group: rules 1, 2 and 4, and for 3 that boxes shrink to centred and bottom text too. All 29 lab documents are exact (2,650 of 18,589 letters were off before). Rule 4 is also used for boxes of VML and DOC files: of 69 real documents that changed, none got worse and 3 became exact. They don't cut outlines this way (`tdf134618.doc`); how they do isn't measured.
- **Text boxes in DrawingML groups and canvases** · *built, but for one pixel* (31 December, 234 boxes in the real documents; `build-objects/tools/gt.py`, `gtfit.py`). None of this holds for single boxes, VML groups or DOC files.
  - Behind the text of each, Word's PDF has a picture that is empty: every pixel is see-through, also when the text is underlined or highlighted. The outline's inside, less the top and bottom insets but not those at the sides, is rounded to whole twips, then to dots (229 of 234). At least a dot is left. A pixel is three dots, a part of one is dropped, and sometimes the last pixel of a multiple of three is lost too. When is unknown: 92 of 136 sides are right.
  - Underlines, strikethrough and highlights are on exact dots in the PDF, without the page's scaling (word-text.md, PDF numbers). The letters have it.
  - Not measured: turned boxes, and boxes narrower than their insets (`tdf103975_notPageBreakD`: 25 pt wide).

### 3.8 Outlines: ends, corners and dashes · *built*
Measured on 31 December 2026 in mode 15 with every combination (`build-objects/tools/pens_lab.py`: `pen_dml`, `pen_vml`, `dash_dml`, `dash_vml`, `presets_*`), all as predicted except the list of presets.
- **DrawingML:** ends (`cap`) and corners as written, else from the theme's line style. Without a word the ends are flat (`0 J`) and the corners round (`1 j`).
- **Presets that never have round corners:** 31, among them the plain arrows, most stars and the maths signs (`geom::MITRED`). They are mitred even with `<a:round/>`; `<a:bevel/>` works.
- **VML and DOC:** a solid outline whose every part is closed has round ends (`1 J`) whatever `endcap` says; others are as written. Corners are round unless the shape or its type says otherwise, but `v:rect` is always mitred and `v:oval` always round. Built-in types in a DOC are mitred like their VML types (seen in real documents, not measured by type).
- **Dashes** are PDF dashes in line widths. Round or square ends count as part of the dash: it is one width shorter and the gap one longer. Square ends on a closed outline are drawn flat, with the plain pattern.
- The thinnest outline is 0.14 pt (3.6).

### 3.9 Outlines: paths, curves and arrow heads · *built*
Measured with every preset and with 255 heads (`presets_none`, `pen_*`, `head_*` in `build-objects/tools/pens_lab.py`). All heads agree but three with an extra zero-length step; all presets but the accent bar of the six accent callouts and one more outline.
- **One path of the preset's definition is one PDF path**, with all its pieces, filled and stroked separately. Letters of WordArt and lines of page art are strokes of their own.
- **Curves stay curves.** An arc is a Bézier curve for each quarter from its start and one for the rest. An upright rectangle goes from the bottom left along the bottom.
- **VML ovals and round rectangles** go the other way round than DrawingML's, from the left end of the top.
- **A straight line with heads** is filled: the shaft's outline, then the head at its start and the one at its end, each from the side on the line's right as seen from the tip. An open head's strokes end in two quarters, and their inner edges go on past each other to where the strokes start.

---

### 3.10 Shapes on their side · *built*

Measured in `turn_15`, `turn_14`, `turn_12`, `turn_11` and `turn_none`, 80 random DrawingML shapes each, floating by offsets and turned by 45, 60, 90, 180 or 270°. All five are exact.

- **On its side** is a shape turned by 45° up to 135°, or 225° up to 315°. It takes a box of `h` by `w` with the same centre.
- **Its place is that box's**, cut to whole twips from the uncut EMUs: left `floor((x + (w − h) / 2) / 635)`, top `floor((y + (h − w) / 2) / 635)`. Its width and height are each cut on their own.
- **Mode 12, and files without a compatibility mode,** cut the upright box instead and turn it about its centre, which may leave half twips. Mode 11 does as 14 and 15.
- Not measured: VML (`n751117` has its half twips cut too, but its top is rounded up), negative offsets, parts of groups, sizes relative to the page, and wrapping in mode 11.

### 3.11 VML WordArt and watermarks · *built*

Measured on 31 December 2026 in `wm_letters` (79 page-filling letters of 8 fonts, mode 15) and six real watermarks. Only text between two straight lines was measured, not text on an arch or between curves. The rules were fitted to these letters, not predicted beforehand.

- **Letters** are the font's outlines at 2048 units an em, hinted for black and white at that size (Calibri's N moves by 9 units, Arial's hardly at all). Points are cut to whole units, points halfway between two curves are halved after that and rounded, and so are the handles of the curves.
- **The em** reaches down by the font's Windows descent (`usWinDescent`), not the one in `hhea`. The text's advance width fills the box's width, the em its height.
- **Every edge is a curve**, a straight one too, with handles a third of its length. Each handle is then stretched by 50/49 up and down, in the box's final proportions before it's turned, and brought back to its length. So upright and level edges stay straight and slanted ones bend a little (576 edges and 800 curves within 0.1 unit).
- **Open:** Word's points are about 0.006 pt further left than ours, with a spread of 0.008 pt either way. It looks like a grid of its own besides the PDF's two decimals.

### 3.12 Aligned VML and DOC shapes · *built, but for turned outlines*

Measured in `wmpos_15`, `_14`, `_12` and `_11`: 64 shapes each with random sizes, turns and alignments. The modes agree.

- **What's drawn beyond the box counts**, with the handles of its curves. The near side goes out to a whole pixel (0.75 pt) from the box's corner. The far side does too, counted from that same corner, so the box and what's past it are rounded together.
- **Centring** halves in 65536ths of a point (each edge and the size rounded to them, the half cut) and then rounds to whole twips. That decides 35 of 37 half twips; the two others are on their side.
- **Without an outline** a shape is as large as the nearest whole pixels, if that's more than its size (not WordArt). Ovals go a pixel further up, and sometimes to the left. Not built.
- **Aligned VML pictures too** (1 January 2027, synthetic prints `csz*`/`cs*`/`cwrap`/`cright`/`cleft`/`wm*`): the far sides take the nearest whole pixels of room, the near sides none, and centring halves as above. A 101pt picture centred in A4 margins (72pt) starts at 247.0pt, not the exact centre 247.15pt; right/bottom-aligned it ends 0.25pt short of the margin; left/top-aligned it starts at the margin. Sizes 90–111pt and 100.0–102.0pt in 0.1pt steps all fit; square wrapping agrees. The 450.8×338.1pt watermark in `pictureWatermark` starts at 251.8pt down the page, as this predicts. Turned VML pictures and relative sizes were not checked. Wrapped VML pictures take the same far-side room on the right for wrapping (`offwrap`: text beside a square-wrapped 101pt picture at the margin starts at 182.3pt, the 9pt distance past 173.25pt, not 182.06pt). Below, only alignment takes it: a top-and-bottom wrapped 79.2pt picture in `01c5b563472f.doc` pushes no line down, and adding the room there moved 12 lines.
- **Wrapped ones follow the far-side rule too** (31 December): `tdf173671_textlineTop.doc` has 0.45 pt below its box of 119.4 pixels, not 0.75. So do `e69af22b760a` (18 shapes), `n757890` and the row of `ole-in-text-box-in-table.doc`. DOC shapes take as much room on the right as on the left (5 of 6 within 0.05 pt, the line 0.1).
- **Not right yet:** turned shapes with an outline (up to 2 pt too little room) and some on their side. Word's distances are whole pixels from the corner of the box *before* it's put on its side. Beyond the turned corners, an outline of 4 pixels always adds 4 to 5 and then rounds up, one of 1 or 2 pixels adds a pixel less on some sides. No rule for which yet.

### 3.13 Text beside a text frame (`w:framePr`) · *built*

Measured 1 January 2027 with synthetic documents printed in Word (lab `old-frames`,
batches 1–9, about 390 documents): one frame and ordinary text, varying the gaps at
its sides in twips, `hSpace`, `wrap`, frame width, column width, indents, font size
and modes 11, 12, 14 and 15, then two frames and a frame with a picture. A stored
frame offset is a twip more than the place it gives (`placed_to_pt`), so the widths
below are the gaps as placed: a frame stored at `w:x="1441"` leaves a 1440-twip gap.

- Frames partition the column. A gap between two frames, or between a frame and
  either edge of the column, holds text only when it is **at least 1440 twips**
  (1 inch) in modes 11, 12 and 14 and with no compatibility mode, and **at least
  360 twips** in mode 15. A twip less on either side and the line goes on the
  frame's other side; if no gap holds text, it goes below the frame. Gaps are
  measured to the frame's wrap edge, so `hSpace` counts in them (a frame stored
  at 1800 twips with `hSpace` 360 leaves a 1439-twip left gap and holds no text
  there in old modes; `hSpace` 359 leaves 1440 and does), and paragraph indents
  don't: they only decide whether the first word fits in the lane that is left.
  Frame width, column width and font size don't change the widths. `wrap` `auto`
  and a missing `wrap` behave as `around`; `notBeside` puts the text below and
  `none` lets it run through.
- Other objects split a gap that holds text into lanes as in §3.1 (at least
  360 twips), on either side of the frame. So text between a picture and a frame
  follows the 360-twip lane rule, not the 1440-twip one, provided the whole gap
  beside the frame holds text; a picture in a 1439-twip left gap in an old mode
  still leaves no text there. Two overlapping frames act as their union, and a
  picture inside the gap between two frames splits it the same way.
- The same rule does **not** hold for the other floating things. A picture with
  square wrapping holds text in a 360-twip gap on either side in every mode
  (359 holds none). A floating table holds text in a 720-twip left gap in old
  modes and in mode 15 alike (its exact least gap wasn't measured: the table's own
  edges move with the mode, so a stored 480 twips holding none and 540 holding
  text in an old mode isn't a clean width).
- **Two frames in old modes** (1 January 2027, random text beside two frames in mode 14, `gr14b`): when the paragraph before the frames wraps around the second frame, the first frame stays where it was first put, against the paragraph as laid out without the second frame; it doesn't move down with the paragraph's extra line. From Word 2013 it moves with the text. Lines right 924 → 949 of 995, documents wholly right 12 → 13 of 14; mode 15 unchanged. Not checked: three or more frames, or a frame before a picture that makes the text wrap.
- Not checked: a frame inside a table cell (the probe's table width wasn't what it
  was meant to be), a floating table or a tight/through picture splitting a frame
  gap, and drop caps. A negative `hSpace` or `vSpace` is no space.
  Right-to-left paragraphs follow the rule on the physical sides. In several
  columns the rule applies within each column, but Quire's text already goes into
  the next column beside a frame where Word fills the first column below it;
  that is older than this rule and unchanged by it.

## Rules discovered that are NOT about pictures (for other builders)

These rules surfaced during mixed-document exams and belong to text, lists, and tables rather than images:

1. **List label font metrics on line 0** · *confirmed* (`predict.py:parse_numbering`, `layout.py:Layout.paragraph`, `Layout._paragraph_wrap`; checks `r7listwrap_m15/14/12/11` 17/17, `r7listfont2/3`). A list level's `<w:lvl><w:rPr>` font, size, bold, and italic participate in line 0's `ascent + gap`, `descent`, and multiple-spacing `tall` metrics alongside the paragraph's text runs (e.g., an Arial `-` bullet on Times New Roman/Calibri text shifts every list item's baseline by ~1 dot).
2. **Line break after an overflowing object followed by a space** · *confirmed* (`layout.py:Layout.paragraph`; checks `r7picbreak_m15/14/12/11` 16/16, `r7picbreak2` 20/20). In mode 15, trailing space(s) immediately after an overflowing inline object are consumed on that line so the next line starts flush at the margin without a leading space; modes 14/12/11 keep the leading space on the next line.
3. **Plain right/center alignment dot edges on A4** · *confirmed* (`layout.py:Layout.paragraph`; checks `r4_fix3*`, `r4_prm11`, `r4_prA4m11`). Right/center edges round from absolute page coordinates (`rnd((ml + eff_left) / 2.4)`, `rnd((ml + text_w - right) / 2.4)`) rather than adding separately rounded margin + text width (fixes 1-dot misses on A4 where `text_w` is fractional in dots; rare exact half-dot ties remain).
4. **Table `w:trHeight/@hRule` defaults** · *confirmed* (`predict.py:parse_table`; check `r2hr` 6/6). Missing `hRule` on `w:trHeight` defaults to **`atLeast`**; explicit `hRule="auto"` ignores `w:val` completely (automatic height).
5. **Dropped `spaceBefore` after a page break pushed by a float** · *confirmed* (`layout.py:Layout._paragraph_wrap`; checks `q5p` 35/35, `r4_fix1m15/14/12/11` 64/64). When a page break drops `spaceBefore`, the first line keeps the dropped amount inside rule-14 baseline rounding (`top' = top - before`, `box.before = before`), while a wrap push restores the dropped `spaceBefore`.
6. **Spaces excluded from line `A`/`D` metrics** · *confirmed* (`layout.py:Layout.paragraph`; checks `probe1`, `q3m*`). Space characters do not contribute to a line's maximum `ascent + gap` or `descent`; an all-space line falls back to the paragraph mark.

---

## Refusals and corpus impact (613 web `.docx` files)

What `predict.py` refuses rather than guessing, and how many real documents in `quire-corpus/web` (613 `.docx` files, skipping `mc:Fallback`) use each:

| Refused feature | Web `.docx` affected | Notes |
| --- | ---: | --- |
| Non-fallback VML (`w:pict`) | 50 (8.2%) | 20 with `v:imagedata`, 14 with `w:txbxContent`; also 132/293 converted binary `.doc` |
| Non-rectangular DrawingML shapes (`roundRect`, `line`, `straightConnector1`, `ellipse`, callouts) | ~45 (7.3%) | Only `prst="rect"` shapes/text boxes measured |
| Grouped objects (`wpg:wgp`) | 16 (2.6%) | 36 instances |
| Rotated or flipped pictures/shapes (`rot != 0`, `flipH`/`flipV`) | ~6 (1.0%) | 7 picture instances |
| Charts (`dml_chart`) | 3 (0.5%) | Out of area |
| Vertical text in text boxes (`vert != horz`) | 2 (0.3%) | `vert270` |
| Wrapping floats with nonzero `effectExtent`, wrapping floats in headers/footers, text boxes inside tables/headers, `normAutofit`, autofit/merged/complex-border tables, multi-column sections, first/even headers | Subset of corpus | Not measured in this study; refused cleanly rather than guessed |

---

## Part 4: Picture pixels in Word's PDF

Which PDF image XObject (dimensions, `/Filter`, `/ColorSpace`, `/BitsPerComponent`, `/Interpolate`, `/SMask`, and decoded pixel bytes) Word writes for a given source picture and drawn size. Measured on Word `16.0.20729` (Windows `26300`); corpus survey over 613 web `.docx` + `.word.pdf` pairs and 600 LibreOffice pairs is in `QUESTIONS-PIXELS.md`.

- **Reference implementation:** `quire-corpus/sweep/own-images/lab/pixels/predict_pixels.py` (lab probes and Word PDFs in `lab/pixels/in/`).
- **Where `crates/quire-pdf/src/lib.rs` currently differs:** Quire passes source PNG/JPEG/GIF/WebP bytes straight through (`Image::from_png/jpeg/gif/webp`) without Word's `>= 275 dpi` downsampling, Q75 `4:2:0` JPEG re-encoding, Flate-vs-DCT selection, RGBA floor premultiplication with `/Matte [0 0 0]`, inward crop pixel slicing, or repeated-media dominance sharing.

### Pixel blind checks

Predictions (`predict_pixels.py FILE.docx --out-dir DIR`) saved **before** Word printed any PDF; compared against raw PDF XObject samples (decoded without PyMuPDF `/Matte` unpremultiplication) and `/SMask` bytes.

| Seed | Scope | Exact metadata | Exact pixels (diff = 0) | Within <= 1 level | Refused | Misses | Notes |
| --- | --- | ---: | ---: | ---: | ---: | ---: | --- |
| 1101 | 32 `p1` docs (Pixel Round 1) | 31 / 31 | 31 / 31 | 31 / 31 | 1 | 0 | 100% exact on PNG RGB/RGBA, JPEG RGB, BMP24; 1 refused (GIF) |
| 2102 | 24 `p2` docs (Pixel Round 2) | 15 / 15 | 15 / 15 | 15 / 15 | 9 | 0 | 100% exact on non-resampled arbitrary-DPI docs; all 6 resampled refusals verified **6/6 exact** on P4 target dims (`7×5` to `274×206`) |
| 3103 | 40 `full` docs (Pre-Round 3) | 13 / 15 | 13 / 15 | 13 / 15 | 25 | 2 | 13/13 non-cropped exact; 2 misses were inward-cropped docs before Round 3 crop support landed |
| 4104 | 48 `full` docs (Final Round 3) | **29 / 29** | **28 / 29** | **29 / 29** | 19 | 1 | 100% metadata exact across PNG RGB/RGBA/P/L/1/`gAMA`, GIF P/`tRNS`, JPEG RGB/L, BMP24, crops, `biLevel`, `grayscl`; sole miss is 44/6144 pixels off by ±1 in one `/DCTDecode` `a:grayscl` gradient; 19 cleanly refused (15 resampled, 1 non-PNG-RGB crop, 1 `alphaModFix`, 1 `lum` contrast, 1 `internal_error`) |

### 4.1 JPEG re-encoding · *confirmed*
- **Functions:** `predict_pixels.py:jpeg75_bytes`, `decode_jpeg_rgb_bytes`, `decode_jpeg_gray_bytes` · **Lab checks:** `e1`, `e2`, 746/746 non-alpha DCT streams, 826/826 SOF0/QTAB corpus checks; blind seeds `1101`, `2102`, `3103`, `4104`.
- Word **never passes a source JPEG through unchanged** (0/412 in web+LO corpus; 56/56 synthetic JPEGs including 4×4 solid re-encoded).
- Every RGB `/DCTDecode` stream is **byte-identical** (after stripping APP1 Exif and zeroing JFIF density) to `libjpeg` / Pillow `quality=75, subsampling=2` (`4:2:0` `(2×2, 1×1, 1×1)` even on odd sizes, standard IJG Q75 luminance/chrominance tables, standard Annex K Huffman tables). Grayscale (`L`) JPEG sources emit `/DeviceGray` 8 bpc `/DCTDecode` byte-identical to Pillow `quality=75` `L`. Decoding both with MuPDF gives **0-level max diff**.
- Unresampled RGB/L JPEG sources always emit `/DCTDecode`.

### 4.2 Flate, raw fallback, `/Interpolate`, and compression choice · *confirmed (lossless/Interpolate); heuristic unknown*
- **Functions:** `predict_pixels.py:zlib6`, `choose_raw_or_flate`, `image_features`, `tree_dct` · **Lab checks:** `e1` (73/73 Flate), `raw{4,5,6,8}`, `e37`, `mode15/14/11`.
- `/FlateDecode` is **byte-identical** to standard `zlib` level 6 (header `78 9c`).
- Raw fallback (no `/Filter`) is emitted iff `len(raw_bytes) <= len(zlib6(raw_bytes))` (ties choose raw; for RGBA evaluated on premultiplied RGB).
- `/Interpolate true` iff `/DCTDecode`; `false` for `/FlateDecode` and raw (confirmed on 1,221 synthetic + 412 corpus DCT XObjects).
- Compatibility modes 15, 14, and 11 emit identical image XObjects.
- **DCT-vs-lossless choice on non-JPEG RGB (*unknown*):** proven spatial-order invariant (`e4`, `e19`, `e21`, `e25`) and not simply compressed stream length; depends on the pixel-value histogram including value positions (`e11`–`e33`). 1-bit gray is never DCT; indexed palette/GIF with `<= 2` rendered colours stays lossless. `predict_pixels.py` uses a fitted histogram decision tree (`tree_dct`, ~98.7% self-check, 29/29 on blind seed 4104) as a pragmatic approximation, not a confirmed rule.

### 4.3 Transparency and `/SMask` · *confirmed*
- **Functions:** `predict_pixels.py:decode_media`, `parse_gif`, `pack_bits_rows`, `parse_docx` · **Lab checks:** `e34`–`e37` (39/39 SMask, 29/29 Flate main, 22/22 DCT main); `r3_p6a/b/e`; blind seeds `1101`, `2102`, `4104`.
- **8-bit RGBA / LA PNG (and palette PNG with `tRNS`):** main RGB is premultiplied with **integer floor**: `floor(rgb * alpha / 255)` (for Flate, raw, and DCT; DCT-vs-Flate decision uses original unpremultiplied RGB).
- `/SMask` is emitted iff any pixel has `alpha != 255`: 8-bit `/DeviceGray`, `/Matte [0 0 0]`, `/Interpolate false`, byte-exact to source alpha, `/FlateDecode` (`zlib6`) or raw by `W * H <= len(zlib6(alpha))` (never DCT). Binary `0/255` alpha in RGBA8 stays 8-bit.
- **GIF `tRNS` (when `/Indexed`):** emits a 1-bit `/DeviceGray` `/SMask` (MSB-first bit-packed rows padded to byte boundary, `zlib6` byte-exact, no `/Interpolate` or `/Matte`) whenever the GIF `tRNS` block is present (even if unused on indexed path), replacing the transparent palette entry with `FFFFFF`. On tiny/DCT GIFs that expand to RGB, uses an 8-bit `/SMask` + floor premultiplication.

### 4.4 Colour spaces, palettes (`/Indexed`), greyscale, 1-bit, and profiles · *confirmed (except CMYK)*
- **Functions:** `predict_pixels.py:parse_png_chunks`, `parse_gif`, `pack_indices_rows`, `decode_media` · **Lab checks:** 12 P6 docs `r3_p6a`–`r3_p6k` (**252/254** exact; 2 misses from cross-media dedup), `r3_p6c_0`; blind seed `4104`.
- **PNG `L` (8-bit greyscale):** expands to `/DeviceRGB` 8 bpc.
- **PNG `1`-bit greyscale:** stays `/DeviceGray` 1 bpc lossless (MSB-first packed bits, never DCT).
- **PNG `LA` (8-bit greyscale + alpha):** expands to `/DeviceRGB` 8 bpc + 8-bit `/SMask` (floor premultiply).
- **PNG palette (`P`, colour type 3) without `tRNS`:** bit depths `1`, `4`, and `8` emit `/Indexed /DeviceRGB` preserving bit depth, indices, and palette bytes; bit depth `2` expands to `/DeviceRGB` 8 bpc. Tiny indexed images expand to `/DeviceRGB` when **`width * height <= 265`** (measured on palette bpc 8 and GIF).
- **PNG palette with `tRNS`:** always expands to `/DeviceRGB` 8 bpc + 8-bit `/SMask` (floor premultiply; all-255 `tRNS` emits RGB without `/SMask`).
- **GIF (single frame):** `/Indexed /DeviceRGB` 8 bpc with palette preserved and padded to at least 4 entries (`FFFFFF` for transparent entry; expands to RGB when `width * height <= 265` or DCT chosen).
- **Colour profiles & chunks:** Word **ignores** PNG `gAMA` (`0.35..2.2`), PNG `sRGB` (intents 0–3), PNG `iCCP` (sRGB, Adobe RGB, ProPhoto RGB), and JPEG `ICC` profiles (`max diff = 0` vs untagged, `r3_p6c_0`).
- **CMYK JPEG (*built 1 January 2027*):** Word converts to `/DeviceRGB` 8 bpc `/DCTDecode` (`r3_cmyk2`), whether or not it shrinks them by the plain rule (31 December 2026: 2792×813 drawn 170.5 pt wide → 473×138, 677×288 → 212×90, 577×261 in a header drawn 138.5 pt wide → 384×173). The conversion is ICC-like, not the simple formula: flat CMYK (255,0,0,0) prints as RGB (0,158,214), (0,255,0,0) as (232,37,131), (0,0,0,255) as (23,23,23). No known profile matches (US Web Coated SWOP v2 gives (0,174,239), (236,0,140), (35,31,32)); Word's blue and green are duller. Built as a measured table instead: every combination of {0, 64, 128, 192, 255} printed as flat patches in Word (`cmyk5.docx`, 625 patches), quadrilinear interpolation between them. On held-out patches ({42, 127, 212}^4, 81 patches, `cmyk-heldout.docx`) that is 1.1 levels out on average and 5.2 at worst; on an earlier {0, 85, 170, 255}^4 grid, 1.1 on average and 11.8 at worst (single cyan 170, where Word's curve has a kink). The table is measured from Word's output; no profile file is in the repository. Whether Word converts before or after shrinking, how it treats an embedded CMYK profile, and adjusted CMYK pictures are not checked; adjusted CMYK stays full size.

### 4.5 Downsampling trigger, target dimensions, and resampling kernels · *P4 confirmed; P5 coordinate grid unknown*
- **Functions:** `predict_pixels.py:parse_docx` · **Lab checks:** `p4a`, `r2x_nosamp`, `r2x_gt289`, `r2x_eq288`, `p5probe18–23`, `p5large2`, `r2x_fl`, `r2x_aconst`, `r2x_lg_jpg`; blind seed `2102` (6/6 resampled dimensions exact from `7×5` to `274×206`).
- **Trigger & target dimensions (*confirmed*, per axis independently):** with `tw = floor(extent_emu / 635)`:
  - Trigger downsampling iff **`1440 * source_px >= 275 * tw`** (`>= 275 dpi`; equality triggers).
  - Target pixel dimension: **`D = max(1, (5 * tw - 1) // 36)`** (explains `1440 tw → 199 px`, `720 tw → 99 px`, and small icons like `16×16 → 6×6`).
  - Plain raster pictures are never upscaled below the trigger. `w:defaultImageDpi`, `w:doNotCompressPictures`, and compatibility modes 14/11 had no effect in tested cases.
- **Adjusted and fill pictures shrink by the same rule, except palette PNGs** (31 December 2026, palette exception 1 January 2027): a 512×512 JPEG filling a 122.9 pt shape with transparency is 341×341 in Word's PDF, the plain target for that drawn size. A 2244×300 palette PNG drawn 538 pt wide with adjustments stays 2244×300 in Word's PDF (the plain rule would give 1495×199), so adjusted palette PNGs are kept at full size; adjusted CMYK JPEGs, 1-bit PNGs and GIF/BMP pictures are also kept at full size, as in the plain path. Whether Word adjusts before or after shrinking, and which other adjusted formats shrink, was not checked.
- **1-bit pictures keep their full size below 750 dpi, and shrink to about 600 dpi above it** (built 1 January 2027): 10 palette PNGs in Word's stored PDFs of three documents (117×116 to 2032×1173, drawn at 300 to 363 dpi), and a grey one of 1500×1500 at 401 dpi, stay whole; 1661×1017 drawn about 141 pt wide (850 dpi) becomes 1181×726. Word prints (`onebit-dense.docx`, `onebit2.docx`, `onebit3.docx`, `onebit4.docx`) pin it down: whole at 745 and 749 dpi, shrunk at exactly 750 dpi. Each axis goes by itself: with `D = (5 * tw - 1) // 12`, it becomes `D` pixels from 750 dpi up (by its exact size, not rounded), and else stays whole. That gives 1300×900 at 760, 900 and 1000 dpi its 1026×710, 866×599 and 779×539, and 1500×603 its 1199×482. Of 44 printed pictures 43 have Word's size (the other is 1005 pixels wide, not 1006). The pixels are the large regime's Fant area average on 0/255, thresholded at 128, staying 1-bit: exact on all twelve shrunk pictures in `onebit2.docx` and three in `pics43.docx`. A black-and-white palette prints as `/DeviceGray` 1 bpc rather than `/Indexed` (12 such pictures in Word's stored PDFs; flat prints at 200 and 850 dpi, `pal1.docx`, `pal4.docx`), while a red/blue palette stays `/Indexed` and shrinks the same way. Cropped, adjusted, GIF and BMP 1-bit pictures are not checked.
- **Kernel regime switch (*confirmed*):** `max(vis_W, vis_H) <= 419` (visible cropped pixel span; `src` for uncropped) uses a 2-tap point-bilinear kernel with horizontal weights on an exact `1/2048` grid; `>= 420` uses separable horizontal-then-vertical 8-bit Fant area averaging (`step = (n << 16) / d`, `inv = (d << 16) / n`, `out[i] = ((acc * inv) + (1 << 31)) >> 32`, with `k1 = min(u1 >> 16, n)` so exact rational ratios like `500 -> 200` include the final pixel).
- **Resampled RGBA (*confirmed*):** Half-up premultiply `(rgb * a + 127) / 255` → resample RGB and alpha independently → 16.16 unpremultiply `u = min(255, (q * ((255 << 16) / a)) >> 16)` → PDF floor premultiply `(u * a) / 255` with `/Matte [0 0 0]` `/SMask` (0 diffs across >11M samples on `p5large2`, `r2x_fl`, `r2x_lg_jpg`, and 16 real Word PDFs).
- **Unknown:** exact small-regime coordinate warp (`-0.7..+2.2` units of `1/2048` px vs `x * S16`). Built 31 December 2026: small pictures now shrink to Word's dimensions with centre-sampled point bilinear (200×142 at 37.2 pt → 103×73, 236×283 at 61 pt → 169×203, 193×164 at 49.5 pt → 137×116 in Word's PDFs); pixel values can still differ by the unknown warp.

### 4.6 Crops (`a:srcRect`) and pixel slicing · *confirmed (non-resampled + large-regime crop+downsample)*
- **Functions:** `predict_pixels.py:round_half_up`, `crop_axis`, `parse_docx` · **Lab checks:** `r3_p7_0/1/2`, `r3_p7b/c/d/f` (19/19), `r3_val_0`, `cds_b_only/t_only/t_int/l_only/tb_both/4side/outward/rgba` (8 lossless Word lab cases, 31 December 2026); blind seed `4104`.
- For an axis of source length `N` and crop attributes `(a, b)` in `1/100000`:
  - `start0 = round_half_up(max(a, 0) / 100000 * N)`
  - `visible_C = round_half_up(N * (1 - max(a, 0)/100000 - max(b, 0)/100000))`
  - Non-resampled output is the exact pixel slice `[y0 : y0 + visible_Cy, x0 : x0 + visible_Cx]` preserving Word's data format: Q75 JPEG for cropped JPEGs (`ImageCrop`, `23d7a0d6ece9`), lossless/black-matted PNG for cropped PNGs (`tdf107020`, `891e54be7bda`), `/Indexed` + 1-bit `/SMask` for cropped GIFs (`test_GIF_ImageCrop`). Pure outward crops keep all `N` source pixels; mixed crops slice only positive sides.
- **Crop + downsampling trigger (*confirmed*):** per axis `1440 * S >= 275 * tw`, where `S = visible_C` (integer) for pure inward crops (`a >= 0, b >= 0`) and `S = V = N * (1 - a/100000 - b/100000)` (continuous virtual visible span) whenever either side is negative (`a < 0` or `b < 0`).
- **Triggered crop output dimension (*confirmed*):** `max(1, floor((5 * tw * C_cont / V - 1) / 36))` where `C_cont = N * (1 - max(a, 0)/100000 - max(b, 0)/100000)` (reduces to `D(tw)` for inward crops). Small-regime cropped pictures (`max(vis_W, vis_H) <= 419`, seen in `cds_4side` `344×314 -> 138×125`) use small-regime point bilinear and can differ by +1 on exact multiples of 36.
- **Large-regime (`max(vis_W, vis_H) >= 420`) crop + downsampling (*confirmed 2-pass pipeline*):**
  1. **Pass 1:** Fant box-resample the **full** uncropped source `(src_W, src_H)` to `full_W = round_half_up(src_W * dst_W / vis_W)`, `full_H = round_half_up(src_H * dst_H / vis_H)` (or `src` on an untriggered axis).
  2. **Pass 2:** Extract `[dx, dx + span_x] × [dy, dy + span_y]` into `(dst_W, dst_H)` where `dx = x0 * dst_W / vis_W`, `dy = y0 * dst_H / vis_H`, `span_x = min(dst_W, full_W - dx)`, `span_y = min(dst_H, full_H - dy)`. Integer-aligned extracts (`cds_b_only`, `cds_t_int`, `cds_outward`, `fdo78659` header, `57e757ddb608`, `0e5c6808c5d5`) are exact slices with **0 diffs**; fractional offsets use 2D 1/2048-grid bilinear interpolation (`58ed99ccf865` 0/301,263 diffs, `00d25f3c445f` max diff 1 on 2/34,629 RGB + 6/11,543 SMask, `6e79159d76ac` max diff 1 on 85/45,696, `bede76b73840` max diff 2 on 0.06%).
  - *Open residual:* on fractional top crops (`cds_t_only` row 0–1, `fdo78659` footer, `b110a46829b8`, `8f66a12ee20d`), small ±1..10 residuals remain at isolated edges where Pass 1/Pass 2 fixed-point rounding interacts.

### 4.7 Repeated media and rendered-pixel deduplication · *confirmed (rules measured; predictor refuses)*
- **Lab checks:** `r3_p8_0`, `r3_p8b_0` (10/10 groups), `r3_p6a_0`, `r3_p9d_0`.
- Word deduplicates **rendered main pixel content** across drawings, even across different source files and formats (dedup key appears blind to `/SMask`, reusing the last occurrence's `/SMask`).
- Across repeated uses of the same source media at different target sizes: if one occurrence's target `(dw, dh)` dominates every other occurrence on **both** axes (`dw1 >= dw2` and `dh1 >= dh2`), all share one XObject at that dominant size; incomparable targets (`dw1 < dw2` and `dh1 > dh2`) emit separate XObjects. Different crops or different rendered adjustments emit separate XObjects.
- On equal-dimension ties across different formats, the shared XObject representation (`/DeviceRGB` vs `/Indexed`) follows the **last occurrence in drawing order**.

### 4.8 Blip adjustments (`a:lum`, `a:grayscl`, `a:biLevel`, `a:alphaModFix`) · *partly confirmed*
- **Functions:** `predict_pixels.py:gray_lum`, `bilevel_threshold`, `parse_docx` · **Lab checks:** `r3_p9a_0/1`, `r3_p9c/d`, `r3_val_0` (7/7); blind seed `4104`.
- **`a:grayscl` on opaque RGB (*likely / confirmed on 48 flat colours; 1-level diff on 1 DCT gradient*):** `floor((2125*R + 7154*G + 721*B) / 10000)` replicated to `/DeviceRGB` 8 bpc (exact on all 48 lossless test colours; blind seed `4104` had 44/6144 pixels off by ±1 on one `/DCTDecode` gradient). Non-opaque alpha is *unknown* (refused).
- **`a:biLevel` on opaque RGB (*confirmed*):** compute `gray = floor((2125*R + 7154*G + 721*B) / 10000)` and 16-bit fixed threshold `T = round_half_up(floor(thresh * 65536 / 100000) * 255 / 65536)`; emit `255 if gray >= T else 0` in `/DeviceRGB` 8 bpc.
- **`a:lum` brightness on grayscale RGB (`R=G=B`, `contrast=0`, *confirmed*):** `clip(v + floor(b * 255 / 100000), 0, 255)` for `b >= 0`, `clip(v + floor(b * 256 / 100000), 0, 255)` for `b < 0`. On **coloured RGB**, brightness shows ±1 spatial deviations in the rightmost ~128 columns (cause *unknown*, refused).
- **`a:lum` contrast & combined bright+contrast (*approximate/unknown*, refused):** scale `C = 1 + c/100000` (`c < 0`) or `1 / (1 - c/100000)` (`c > 0`), `y ≈ C*(v - 127.5) + 127.5 + O*(C+1)/2`, but exact fixed-point rounding misses boundary values (`c=40000`: 51/256 off by 1).
- **Built 1 January 2027:** greyscale as above, and per channel `y = clip(floor(C*(v - 127.51) + 127.51 + 255.01*b*(C+1)/2), 0, 255)` with `C` as above and `b` the brightness fraction. That is exact on every channel measured in Word prints that day: 32 flat patches (16 greys, 16 colours) at 13 brightness/contrast pairs from -40000 to 40000, all 256 greys at five pairs up to ±70000 (the lossless ones; the rest Word encoded as DCT), and 32 patches at non-round values (12345, 33333, 54321). Brightness is taken to three decimal places first (`bright="33333"` prints as 33300; contrast keeps its full value, `contrast="-12345"`). Why the centre and scale sit a hundredth above 127.5 and 255 is not known; with 127.5 and 255, 180 of 2624 measured channels are one level off. Adjusted pictures with alpha are premultiplied with a black matte like plain ones (below), but Word's main bytes there are sometimes 1-2 levels below `floor(adjusted * alpha / 255)` (flat patches at alpha 64/128/192, greyscale, brightness and contrast), which is not explained yet.
- **`a:alphaModFix` (*unknown*, refused):** SMask approximates scaled 8-bit alpha (`10000 → 25`, `25000 → 64`, `50000 → 128`, `75000 → 191`, `>=99999` omitted on opaque), but main RGB premultiplication has unexplained top-end exceptions (`round(v*A/255) - 1` vs `round(v*A/255)`).

### 4.9 EMF / WMF scope check · *confirmed*
- Pure vector EMF/WMF emit PDF vector paths/Form XObjects with **no Image XObjects**; EMF/WMF containing an embedded raster emit both vector paths and a separate `/DeviceRGB` Image XObject for the embedded raster (`predict_pixels.py` refuses EMF/WMF/SVG).

### 4.10 PDF coordinate space, 5-significant-digit formatting, and image clipping · *confirmed*
- **Lab checks:** `sweep/build-pixels/probe_pdf_fmt.py` (`px_tri_ties`, `px_oval_ties`, `px_rects`, `px_img_upright`, `px_img_rot45`, `px_img_rot30_crop`, `px_img_oval`, `px_bg_letter`, `px_bg_a4`; predictions saved in `pdf_fmt.prediction.json` before Word printed), plus all 104 layout-exact corpus documents.
- **Native PDF bottom-up coordinates (no Y-flip CTM):** Word never emits `1 0 0 -1 0 H cm` (0 of 104 corpus documents and 0 of 9 lab documents). All shape paths (`m`, `l`, `c`, `re`), image clip paths, and image `cm` matrices are written directly in PDF bottom-up coordinates `(x, H - y)`.
- **5-significant-digit operands:** Word formats every path vertex, stroke width, dash length, and image `cm` entry as `f32` to 5 significant digits, rounding exact halfway ties away from zero (`px_oval_ties`: `612.125 → 612.13`, `552.125 → 552.13`; `dml-shape-fillpattern`: `243.125 → 243.13`; `tdf137850`: `296.625 → 296.63`). Odd-EMU shape midpoints truncate in EMU before converting (`(511175 / 2) / 12700 = 20.12496 → 120.12` across, `792 - 120.12496 = 671.88` vertically).
- **Opacities:** Word writes ExtGState `/ca` and `/CA` to 5 significant digits too (alpha 77/255 is `.30196`, 173/255 `.67843`, 36/255 `.14118`, measured in Word's stored PDFs, 1 January 2027). Writing the full f32 (`0.3019608`) instead moves composited pixels by one level over large areas: `tdf117028` (698,249 px), `dml-solidfill-alpha` (40,202 px) and `edba18e8fbb4` (15,192 px) all became exact when opacities were rounded the same way, and 36 documents changed in compare with none worse. Gradient stop offsets were not rounded: that made colours further from Word in gradient documents.
- **Upright rectangles:** Word emits `x y w h re` with 5-significant-digit `(x, H - (y + h), w, h)`, so the top and right edges rendered by viewers are `x + w` and `y + h` of the rounded operands.
- **Image clip paths (`W* n`):** Word clips every DrawingML image (`50/50` in the exact corpus, `4/4` in lab) immediately before `/Image Do`: upright rectangles with `x y w h re W* n`, rotated/cropped boxes with the 4-corner rotated polygon `m l l l l h W* n`, and ellipse/shape-clipped pictures with smooth cubic Bezier curves (`kappa = 4(√2 - 1)/3 ≈ 0.55228475`, `px_img_oval`) rather than polygonized line segments. Uncropped, unshaped upright VML and `.doc` images (`8/8` in the exact corpus, e.g. `n777345.docx`) carry only the page clip, not a per-image box clip; rotated, cropped, or shape-clipped VML images emit their quad/shape clip as above.
- **Tile pictures shrink like plain pictures of the tile's size:** a 1024px JPEG page-background tile drawn at 122.88pt is 341px in Word's PDF (`tdf126533_pageBitmap`, exact after shrinking; the plain-picture target for 122.88pt is 341). Shape picture-fill tiles take the same rule at their tile size; that half is unchecked against a corpus document.
- **Page background overshoot:** Word fills page backgrounds with a rectangle extending past the MediaBox on the bottom and right (`-0 -0.1 612.1 792.1 re` on Letter, `-0 -0.13 595.45 842.05 re` on A4), clipped to the page box, avoiding 15/16 anti-aliasing on the bottom pixel row.

### Open questions (picture pixels)

1. Exact DCT-vs-lossless histogram rule for non-JPEG RGB images (currently a fitted decision tree).
2. Exact small-regime (`<= 419 px`) resampling coordinate/weight generator, large-regime (`>= 420 px`) ±1 rounding residual, resampled RGBA premultiply/unpremultiply rounding chain, and resampled JPEG max-7-level diff.
3. Exact `a:grayscl` rounding on smooth gradients (source of the single ±1 `/DCTDecode` miss on seed 4104) and `a:grayscl` with non-opaque alpha.
4. `a:lum` coloured-image spatial ±1 brightness deviation, exact `a:lum` contrast and `bright + contrast` rounding, `a:alphaModFix` main/SMask rounding, `a:duotone`, `a:clrChange`, and adjustment combinations.
5. `CMYK` JPEG → `/DeviceRGB` conversion table (`r3_cmyk2`).
6. Cross-media rendered-pixel deduplication representation/SMask precedence (when dominant size and last-occurrence format disagree) and wiring repeated-media sharing into `predict_pixels.py`.
7. Crops on palette/grey/JPEG/BMP, crop half-pixel ties (`start0 + visible_C > N`), and crop + adjustment combinations.

