# How Word sets table widths

## State and next steps

Measured fixed cells, single borders, alignment, basic/bordered autofit, Unicode break pieces, empty/multiple-paragraph/mixed-font cells, table and cell percentages, noWrap, horizontal/vertical merged cells and Table Grid style precedence. Open: nested tables, the exact origin of the positional weights in spanning-cell minimum distribution (measured table and fallback in `model.py`), a few residual ±1-dot width-rounding ties (border/text-width and mixed-percent edges), and random page-margin right-alignment ties (`paper` 5/640). Scripts and raw PDFs are in `quire-corpus/sweep/flash-table-widths/`; `model.py` is the only current model (older models are in `old/`).

## Measuring the edges

[Reference environment](../reference-environment.md). Synthetic DOCX, Letter, inline left-to-right tables, no cell spacing or table style. Each cell has a left-aligned and a right-aligned `x` marker (Arial 12 pt, 50 printer dots); their PDF text origins show both ends of the line. Compare with [Word's page scale](word-text.md) to within 0.006 pt. All widths are twips. `U(t) = round(t × 4096/20)` is in 1/4096 pt; `dots(t)` converts twips to 600 dpi dots, snapping to 1/4096 pt first and rounding half up. Single borders use `B = floor(sz × 2.5)` twips.

**Confirmed, zero indent and padding:** for a grid edge at `X` and cell width `W`, left text limit is `dots(page margin) + dots(X)`; right limit is that plus `dots(W)`, even if the next cell starts a dot earlier/later. `start` varies grid widths by one twip: 120/120 tables exact. With `[1205,1806,2203,1459]`, cell 3 ends at dot 2173 and cell 4 starts at 2172.

## Fixed rectangular tables

**Confirmed for positive grid/dxa widths, including auto cells.** Each column takes the largest request across rows: own positive dxa `tcW` (even if smaller than the grid), else its `gridCol` (360 if missing). Without a table width use these requests; otherwise:
1. Target `T` is `tblW` dxa, or `round(whole × pct / 5000)` for a percent table. `whole` is the text area in borderless mode 15; with borders it is the same whole as autofit below.
2. Growing scales all requests proportionally. Shrinking reserves `left pad + right pad + 20` per column and scales excess above the minimums to fit.
3. Round each width to whole twips independently, then bring their sum to `T` by adding/subtracting one twip per column from the left. Accumulate integers for `X`.
4. With side pads `L,R`, replace `dots(X)` by `dots(snap(X)+snap(L))` and `dots(W)` by `dots(W−L−R)`.

`fixed` seed 100: 720/720 exact across auto, grow, shrink, table percent, absent grid and conflicting rows (120 each). Leaving a percent table target fractional loses 21/120 in the percent group. Percent **cells** are covered below.

## Alignment and text limits without borders

**Confirmed**, modes 15, 14, 12, 11. `F = text area − grid width`, `I = table indent`, `M = first cell's left margin`. Grid edge offset in fine units:

| Alignment | Mode 15 | Modes 14, 12, 11 |
| --- | --- | --- |
| Left | `U(X + I)` | `U(X + I − M)` |
| Center | `U(X) + floor(U(F)/2)` | `U(X + floor(F/2))` |
| Right | `U(X) + U(F)` | `U(X + F + M)` |

Works for negative `F`; old right uses the first cell's left margin even with a different last right margin; center/right ignore indent. Add `U(L)` for this cell's left margin, then round to dots; add paragraph left indent in dots separately. Right limit from the same origin is `U(W−L−R) − U(right indent)`, rounded once. Cell margins override table margins; omitted both gave 108 per side. `geometry`+`inside` seeds 51/212: 2,103/2,103 borderless tables exact (480 individual margins, 480 paragraph indents; page margin exact 600 dots).

## Single borders: horizontal positions

For cell `i`, let `l = ceil(B_left/2)` (outer left border), `r = floor(B_right/2)`, cell left border `B_cell`, `q_i = floor(B_cell/2)`, cell margins `m_i`, `L_i = max(m_i, q_i)`, combined pad `P_i = max(m_left+m_right, floor((B_left+B_right)/2))`, `R_i = P_i − L_i`. The cell content width is `dot(W_i − P_i)`. `B` itself is cut to whole twips: 1/8 pt is 2 (`b5b852dd77c7`, text beside `sz=1` borders). Word's saved grid in `4ffe43ac1132` (2579 and 6904 for 1360 and 3640 of 5236 fiftieths of a percent) confirms that percent widths leave out both halves rounded up, and whole-twip columns with merged cells.

**Confirmed** in 1/4096 pt, then converted to dots once (add page-margin fine units first; exact 600 dots at 1440 twips). The last pair is **split**: `U(L_i − q_i) + U(q_i)`, not `U(L_i)`. With `X_i` grid offset and `A` text area, `F = A − sum(grid)`:

| Alignment | Modes 15 | Modes 14, 12, 11 |
| --- | --- | --- |
| Left | `U(ind + l + X_i) + U(L_i−q_i) + U(q_i)` | `U(ind − max(m_first, l) + X_i) + U(L_i−q_i) + U(q_i)` |
| Center | `floor(U(F−l−r)/2) + U(X_i+l) + U(L_i−q_i) + U(q_i)` | `U(floor(F/2)+X_i) + U(L_i−q_i) + U(q_i)` |
| Right | `U(F−l−r) + U(X_i+l) + U(L_i−q_i) + U(q_i)` | `U(F+m_first+X_i) + U(L_i−q_i) + U(q_i)` |

Add `U(pl)` for paragraph left indent; right limit is left dot plus `dot(sum snap(W_i−P_i, −pr))` once. `m_first` is the first cell's left margin. This split corrects the earlier `U(L)` formula, which missed quarter-dot ties.

**Table left edge and ink.** Let `G` be the grid anchor to which the outer left border ink bar is centred (bar width `w=max(1,floor(5B/12))` dots):
- Mode 15: left `G=ind+l`; centre `G=F/2+(l−r)/2`; right `G=F−r`.
- Modes 14, 12, 11: left `G=ind−max(m_first,l)`; centre `G=floor(F/2)`; right `G=F+m_first`. Border width moves the left edge only in mode 15 (and old left when half border exceeds first margin). Old border ink is centred on `G`; mode-15 ink uses `round_half_up((g+ceil(B/2))×5/12)−ceil(w/2)` in the left-aligned case.

Evidence: `uwidth1` 2,304/2,304 (uniform borders all modes/alignments/sizes/margins/indents); `strokes` 2,400/2,400; `geometry` 1,728/1,728; `inside` nonpercent 1,920/1,920. `paper` (borderless random page margins) 635/640; the five misses are right-aligned half-dot ties.

**Line width with borders:** replace `L+R` by `P_i`; line fitting uses `U(W−P_i)−U(left indent)−U(right indent)` converted back, with the text model's 2/1024 twip tolerance. Seed 441: 667/720 before, 720/720 after.

## Autofit widths

**Confirmed, no borders, modes 15, 14, 12, 11.** For each column across all rows:
- Minimum `M`: widest unbreakable piece (exact font advances, at least 120 twips), rounded up, plus padding. A line may break after `-` U+002D, `‐` U+2010, `‒` U+2012, `–` U+2013 or `—` U+2014 (dash kept on the left piece), and at ` ` U+0020, ZWSP U+200B, ZWNJ U+200C, U+2002, U+2003, U+2005 or U+3000. It does **not** break at U+2011, U+2015, U+2212, U+2043, U+00AD, `/`, `\`, ZWJ U+200D, U+2060, U+FEFF, NBSP U+00A0, any other tested space (U+2000/1/4/6/7/8/9/A/202F/205F), brackets, quotes, `%?!…&+=|@_~*#^,.;:`, currencies, `§¶¿¡`.
- Preferred `A`: whole unwrapped paragraph width (at least 120 twips, trailing spaces stripped), rounded up, plus padding; maximum over paragraphs in the cell and rows in the column.
- Mixed fonts/sizes: each character is measured with its run's font and size. Empty cells still have minimum/preferred 120 twips + padding. Multiple paragraphs take the maximum, not sum.

`afmix` 240/240 (modes 15/14/12/11; empty, empty/multiple paragraphs, mixed Arial/Times/Calibri/Aptos/Verdana and 8–18 pt, mixed runs in one paragraph). Break set measured in `brk1` (185/185 one-column autofit tables) and ordinary paragraphs: `wrap4` tests both sides of all 49 characters at a width just below the unbroken line and agrees 49/49; `wrap3` agrees for its 14 cases. Missing Arial fallback advances match `-` for U+2010/U+2011, U+2043=815, U+205F=468, U+3000=2048 and zero for joiners/BOM. `fmb` realistic text 240/240; `gb` realistic Insert-Table text (font/size/percentage variations) 260/260. Non-blind retests only; the saved blind run was before this set.

**Target and sharing.** `T` is `tblW` dxa, or `round(whole × pct / 5000)`, or for auto width `min(room, max(sum(max(M,D if D else A)), percent expressions))`. `whole` is text area minus `ceil(B_left_outer/2)+ceil(B_right_outer/2)` (mode 15), or text area plus `max(mLeft_first, ceil(B_left/2))+max(mRight_last, ceil(B_right/2))` (old modes). `room = whole − ind` in old modes and mode-15 left; mode-15 centre/right ignore indent. If `sum(M) > T` and `T < room`, minimum widths shrink above padding to fit room. Otherwise start at `M`, add cell dxa `D` then auto `A` widths in proportion to remaining target, share leftover in proportion to current widths, clamp at `M`, and shave excess from columns above `M`. **Rounding:** round each width independently half up, then bring the sum to `T` one twip at a time from the left, but never move a growing column below its minimum `M` (or a shrinking column below its padding): carry that twip to the next column. This fixes the tie in `rows` (`M0=A0=750` kept, column 1 loses one) and all `gb` insert ties; without the bound `fmb9002` 239/240, `gb` 258/260; with it 240/240 and 260/260. Auto, short, long, wrap, multi-row, cell dxa, table dxa/pct: `fitcheck` other 1,200/1,200 exact; `afit8001` basic 360/360, table-width 71/72, 503/504 overall before noWrap/percent rules.

**Bordered autofit.** For sizing only (fixed layout uses floor pads above), cell padding rounds the combined border average **up**: `pad=max(m_left+m_right, ceil((B_left+B_right)/2))`. `afb4` (uniform 1/2 pt border, 108 margins, all modes/alignments/indents) 144/144; `afbvar` 280/280; `fitcheck` 1,440/1,440 exact across every mode/alignment/margin/border.

**NoWrap.** With `w:noWrap`, no explicit dxa uses full unbroken line width `A`; explicit dxa `0` uses widest word + padding; explicit positive dxa `p` uses `max(widest word + pad, p + 8 for each side whose cell margin is exactly 0)`. Preferred dxa is a total width, not content width. `nw8301` 160/160, `nw2` 252/252 (modes, margins 0/1/8/20/50/70/108, sizes 11–14); `text` nw 100/100, `afit8001` nw 72/72.

**Cell percentages.** For `tcW type=pct` value `p` (of 5000), non-percent columns' minimum widths are reserved: `k=min(T/5000, (T−sum M_nonP)/sum P)`; each percent width is `p_i k` (progressively capped at 5000), clamped to `M`, and rounded to whole twips. The remaining `T−sum P_int` is allocated among non-percent columns by the normal rules. With all cells percent, the uniform proportional allocation and balance is used. Evidence: `text` 899/900, `fixed` 956/960, table-percent `inside` 2,399/2,400; remaining misses are ±1-dot width-rounding ties.

## Merged cells

**Horizontal spans, fixed layout.** A spanning cell's left/right marker edges use the summed grid columns as normal; its content request does not change columns unless it is an explicit positive dxa `tcW` larger than the summed widths of its spanned columns. The excess is added to the **last** spanned column; a smaller dxa is ignored. `span_fixed` 30/30 and `span_fixed_tcw` 80/80 (span at any column, ±300 dxa, all modes/alignments).

**Horizontal spans, autofit.** Per-column `M_i` and `A_i` start from non-spanning cells as usual. For each spanning cell with minimum `sm` and preferred `sa`:
- If `sm > sum(M)` and `sm <= sum(A)`, the deficit is distributed among columns with `A_i > M_i` in proportion to `p_i(n) × (M_i + A_i)`, where `n` is the number of active columns and `p_i(n)` are fixed left-to-right positional weights measured for n=2..6 (table below); if a column reaches `A_i`, it is clamped and the remaining deficit is redistributed among the remaining active columns with weights recomputed for the compressed count. If `sm > sum(A)`, the resulting column minima are `sm × (M_i + A_i) / sum(M_j + A_j)`. If all columns have `A_i = M_i`, split equally.
- If `sa > sum(A)`, scale all spanned `A_i` proportionally to sum to `sa`.
- Round fractional constrained minima to whole twips with the same left-to-right rounding.
Evidence: `mg1` span autofit 40/42, `mg2` `span_min_dist` 192/192, `span_vert` 40/40 (also combined span+vertical in `mg1`/`mg2`); the two remaining `span_auto` misses are pre-existing 1-dot rounding ties not span widths. The `p_i(n)` values are: n=2 `[.625,.375]`, n=3 `[.430,.323,.247]`, n=4 `[.329,.268,.218,.185]`, n=5 `[.266,.225,.193,.168,.147]`, n=6 `[.221,.196,.172,.152,.136,.123]`; exact origin of these weights is still unknown (fit models in `sym3..sym15`). Spanning-cell text with missing/uncommon glyphs can also differ slightly from raw hmtx advances (`font3` shows U+2010 fallback is font-dependent; realistic words match).

**Vertical merges.** Continuation cells (no restart) emit no markers, and their content/tcW are ignored for column widths; a vertical merge itself never changes column widths. Fixed `vert_fixed` 30/30, autofit `vert_auto` 42/42. A continuation cell's `tcMar` is ignored for outer table width (outer margins come from the last visible cell of the edge column), but its left margin still supplies the row's `m_first` for old-mode right alignment (`vert_cont` 96/96 including continuation tcW/own margins/vertical-span combinations).

## Table Grid style and direct overrides

A `w:tblStyle` of `TableGrid` supplies single `sz=4` borders on all sides (B=10 twips; direct omitted/zero sides inherit style) and, via `TableNormal`, 108-twip left/right cell margins unless overridden. Direct `w:tblBorders`/`w:tblCellMar` override the style; cell `tcMar` overrides table margins; cell `tcBorders` left/right override that cell's own border width in its padding/split and `q=L−q+q` term, independent of the neighbouring cell. Outer grid anchor and whole-table outer margins use the first cell's left override and last cell's right override (when present), not max with the style. `st1` 540/540 across style-only, direct borders, direct margins, both, cell margins, cell borders and 60 no-style controls; all modes/alignments/width/fit combinations included.

## Blind runs

Predictions were saved before Word printed documents. `fblind9001` (fixed uniform borders + plain autofit) 840/840 tables, 5,616/5,616 positions. `fmb9002` (realistic text) 239/240, 1,831/1,834 in the original blind run; after the minimum-bound rounding and Unicode break corrections it predicts 240/240 (non-blind retest). `fblind9005` (640 tables: 120 realistic autofit, 120 bordered autofit, 100 empty/multi-paragraph/mixed-font, 100 noWrap, 100 mixed table/cell percent with borders, 100 fixed uniform borders) **637/640 tables and 3,541/3,546 positions exact** in the original blind run; the later bound correction fixes the mixed-run edge (638/640 post-hoc), leaving one bordered-autofit edge and one percent-cell edge. `gb`: 260/260 after bound + Unicode fixes (original saved blind 258/260). `fblind9010` (seed 9010, 740 tables with new texts/fonts and merged/style cases) **734/740 tables, 4,825/4,838 positions exact**: all 110 bordered autofit, 60 noWrap, 60 fixed border, 110 fixed percent/table, all mixed-font/multi-paragraph/empty, all 120 Table Grid/style/override cases, all vertical merges and fixed horizontal spans exact; misses are 3 one-dot cell-percentage ties and 3 autofit merged-span tables (two one-dot rounding ties, one 32-dot span-minimum distribution mismatch). New fonts: Georgia/Tahoma/Trebuchet MS/Segoe UI/Courier New matched `font3` 48/50 (only Georgia and Courier New U+2010 fallback differ) and `font2` 42/48 (same U+2010 issue). Repeat: `sh ./py check_final.py <tag>` (saved blind JSON files are in `in/`).
