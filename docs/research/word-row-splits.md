# How Word splits table rows across pages

Where Word breaks table rows across pages, places lines and repeated headers, handles vertically merged cells, and draws borders and shading at page cuts. Measured in December 2026 against the [reference environment](../reference-environment.md) (Word 16.0.20729, Windows 26300, Microsoft Print to PDF 600 dpi, Letter and A4).

Lab scripts, Word PDFs and the reference predictor live in `quire-corpus/sweep/own-row-splits/lab/` (`predict.py`, `round1.md`–`round7d.md`; 5,760 synthetic lab PDFs). Corpus counts and questions are in `QUESTIONS.md`; the owner/Flash method trial log is in `METHOD-LOG.md` (branch `own-row-splits`).

## State and next steps

- **Status:** Stopped per owner stop rule after 10 measurer rounds (Rounds 1–6, 7a–7d) and 4 blind hidden exams (`N = 60` realistic mixed documents each, predictions saved before Word printed them). Core row-splitting, widow/keepLines/keepNext (mode 15), `cantSplit`, `trHeight`, `vAlign`, `vMerge`, and cut-border rules are confirmed/high-confidence; remaining edge cases below are handed off with data and ruled-out ideas for a stronger model.
- **Blind hidden exam progression (`N = 60` mixed docs per fresh seed; 0 horizontal `x` misses, 0 unsupported, 0 hangs on Exams 2–4):**

| Blind exam (seed) | Lines exact | Full exact (lines+rects) | `multi_split_widow` | `cant_and_heights` | `tall_row_3pages` | `vmerge_breaks` | `borders_margins_shading` | `headers_and_splits` |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Exam 1 (`202601`) | 26/60 (43.3%) | 14/60 (23.3%) | 6/10 | 8/10 | 4/10 | 0/10 | 3/10 | 5/10 |
| Exam 2 (`202602`) | 36/60 (60.0%) | 18/60 (30.0%) | 4/10 | **10/10** | 7/10 | 7/10 | 7/10 | 1/10 |
| Exam 3 (`202603`) | **45/60 (75.0%)** | **30/60 (50.0%)** | 6/10 | 9/10 | **10/10** | 8/10 | 7/10 | 5/10 |
| Exam 4 (`202604`) | 44/60 (73.3%) | 25/60 (41.7%) | **9/10** | 8/10* | 9/10* | 8/10 | 6/10 | 4/10* |

*\*6 of Exam 4's 16 line misses (3 in `headers_and_splits`, 2 in `cant_and_heights`, 1 in `tall_row_3pages`, all old modes 11/12/14) are a single Round 7a regression where `vAlign="bottom"` was clamped to remaining page area on overflowing old-mode `cantSplit` rows even without `atLeast > area`. Mode 15 overall reached **24/29 (82.8%)** lines exact on Exam 4 (and 100% on mode-15 `multi_split_widow`).*

- **Next (for a stronger model):** Revert/narrow the old-mode `vAlign="bottom"` clamp to `atLeast > area` only, then resolve the remaining ~10 edge-case interactions documented under [Unknowns and handoff data](#unknowns-and-handoff-data).

## Built

Measured on the 5,760 lab documents (January 2027), Quire puts every word on Word's page in 5,069, so most of what follows is not built yet, whatever the 52 easier documents checked earlier suggested. An at-least height taller than the page area is now clamped to that area on the part that holds the row's last line, instead of carrying its empty rest onto further pages (rule 8; 5,069 to 5,180 pages right, Q34 164 to 240 of 240). From Word 2013 on, headers at a table's start move to the next page whenever the first body row's whole requirement (cantSplit, exact or at-least height, however tall) does not fit below them, even when it cannot fit a fresh page either, leaving the headers alone there (rule 10; 5,180 to 5,223). Before Word 2013, the header repeats above an exact or at-least row taller than the page, needing only room for its first lines (5,223 to 5,307). A row of exact height never splits, even when taller than the page without a header above it (rule 8; 5,307 to 5,376). Widow control, keepLines and keepNext now hold inside a merged cell while its span has rows to come, deferring the text towards the span's last row (rules 5 and 11; 5,376 to 5,400). A merged cell's part on a page likewise ends at the page's bottom when an at-least height would carry it further (5,400 to 5,413). A repeated header needs only room for the first merged line still to come, even when the row's own cells are done (rules 10 and 11; 5,413 to 5,437). A keepNext chain taller than the part of the row on the page is broken and the page filled, rather than cutting inside the kept paragraph (rule 5; 5,437 to 5,464). A line straddling a cut is not drawn again on the next page (5,464 to 5,483). A line taller than the space left is forced whole onto the page, with the cut below it (rule 2; 5,483 to 5,516). The paragraph-boundary cut (rule 4) now measures the paragraph above itself rather than the block above it, so its spacing condition is exact instead of within 1 pt; a wider gap is padding to another cell's break, where the cut falls at the padded top. Three differences were fixed: `hRule="auto"` and zero `trHeight` values are automatic (rule 8); `pageBreakBefore` on the first paragraph of a later row's first cell moves that row (rule 6); a cut at a paragraph boundary falls at the end of the paragraph above with its `spaceAfter`, so the next paragraph keeps the rest of its `spaceBefore` on the new page (rule 4). A merged cell's alignment gap in its whole span is not room its first part needs: the row can start and split under its headers instead of moving whole to the next page (rules 9 and 11; rowlab unchanged at 5,516 pages right, random tables still 169 of 210 exact, words off Word's page 16,825 to 13,921). keepNext inside a merged cell binds only the paragraph's last lines (two under widow control) to the next paragraph, as in an ordinary cell, instead of moving the whole paragraph (rules 5 and 11; rowlab unchanged, random words off Word's page 13,921 to 13,759). A specified height taller than the page area is aligned and cut in the page area from the row's top — an at-least height in any mode, an exact height before Word 2013; from Word 2013 on an exact height is used whole, and a row made tall by its contents is aligned in its whole height (rules 8 and 9; 118 synthetic prints varying exact/at-least, centre/bottom, merged over one, two and three rows, with and without a repeated header, and a smaller page area; random tables mode 14 words missing 51 to 3, the 3 already missing before, mode 15 unchanged). The empty rest of an at-least height likewise does not carry onto a further page when a merged cell is held over the break: what is left of the merged text goes on with the span's next row, and only at the span's last row does it need a page of its own (rule 8; rowlab 5,517 to 5,543 pages right, nothing worse; random tables mode 15 words off 2,058 to 1,152 and mode 14 1,429 to 523, missing unchanged). Not built: a repeated header over an `atLeast` row whose height exceeds the area under the header — Word prints the header alone, then one fragment under a repeated header and omits the rest; Quire splits the row under repeated headers.

## Units

Same units as [word-text.md](word-text.md): layout arithmetic uses exact 1/4096 pt (expressed in dots where 1 dot = 0.12 pt = 2.4 twips); `tw(v) = snap(v / 2.4)` dots; `dots(v)` rounds half-up to a whole printer dot.

For a border of size `sz` (eighths of a point, `single` or `thick`):
- Twips width: `B = floor(2.5 × sz)` twips (odd `sz` drops 0.5 twip).
- Layout width: `L = tw(B)` dots.
- Printed thickness: `P = max(1, floor(5 × B / 12))` whole dots.

---

## Row splitting and page fit

1. **Page bottom limit** · *confirmed (all modes, Letter and A4)*.
   A candidate row or fragment starting at exact `y` fits iff
   `y + H <= tw(page_height_twips - bottom_margin_twips)`
   with no tolerance (equality fits). Word snaps the absolute bottom coordinate `H_page - bottom_margin`, not `tw(top_margin) + tw(text_area)` (which can be 1/4096 pt smaller). Verified at 1-twip transitions on Letter and A4 (`11906 × 16838` twips).

2. **Fragment height and fit** · *confirmed (all modes)*.
   Every page fragment of a split row is laid out as its own mini-row repeating the row's top border, top margin, bottom margin, and bottom border:
   - `off = max_cells(L(top_border_i) + tw(top_margin_i))` (plus previous row's bottom border for non-first rows on the same page; at a page cut, the previous row's bottom border is **not** carried onto the new page).
   - `content` of a cell fragment = sum of **full** line box heights (including multiple-spacing extra, `atLeast` space, and net `spaceBefore` on a paragraph's first line) plus `tw(spaceAfter)` when the fragment ends at a paragraph's last line. Unlike body paragraphs (`word-text.md` Rule 15), cell fit includes both multiple-spacing extra and trailing `spaceAfter`.
   - `mb = max_cells(tw(bottom_margin_i))` over **all** cells of the row — even on continuation pages after the cell supplying the maximum finished on an earlier page.
   - `bb = max_cells(L(bottom_border_i))` (layout width, not printed `P`) for the fragment's bottom edge.
   - `H = off + max_cells(content_i) + mb + bb`.
   - If the row starts at the top of a fresh page and not even 1 line fits, Word forces 1 line onto the page (overflowing the margin). A single line taller than a full page moves to page 2 if starting mid-page, then stays and overflows at page top.

3. **Independent per-cell splitting** · *confirmed (all modes)*.
   Cells in a multi-column row split independently against the same available content height on each page. A shorter cell that finishes on page 1 leaves an empty cell box (with borders and shading) on continuation pages.

4. **Paragraph spacing at cuts** · *confirmed (all modes)*.
   - New unsplit row at the top of a page: a cell's first paragraph **keeps** its full `spaceBefore` in every mode (not dropped like body paragraphs).
   - Split continuation starting at a paragraph boundary (P1 finished on page 1, P2 starts on page 2): P1's `spaceAfter` stays on page 1; P2 on page 2 receives only `tw(max(P2.before - P1.after, 0))`.
   - Split continuation mid-paragraph: no repeated `spaceBefore` on page 2, and no `spaceAfter` on page 1.
   - Body paragraph immediately after a table: starts after the table's final bottom border outer edge plus its `spaceBefore`; if it moves to the next page, its `spaceBefore` is dropped per body Rule 16.

5. **In-cell pagination constraints (`widowControl`, `keepLines`, `keepNext`)** · *confirmed (9/10 `multi_split_widow` in Exam 4; 100% in mode 15)*.
   - **Mode 15 only:** Word enforces `widowControl` (ON by default; `<w:widowControl w:val="0"/>` turns it off), `keepLines`, and internal paragraph `keepNext` inside table cells.
     - `widowControl`: at least 2 lines of the paragraph on each side of a split (page-local lines for paragraphs started on an earlier page).
     - `keepLines`: disallows breaking inside the paragraph; breaks if taller than a page, after which `widowControl` still applies. Exception (confirmed in Round 7c): when column 0's first paragraph has `keepNext`, Word ignores `keepLines` on later paragraphs in column 0 at split level 0 while still enforcing `widowControl`.
     - Mid-page blocked cell: if any cell has 0 legal lines on page 1 under mode-15 constraints (even if the row is taller than a full page), Word moves the **whole row** to the next page first, then splits legally there.
     - Non-column-0 paragraph `keepNext` only affects paragraph boundaries inside that cell (a trailing `keepNext` on the last paragraph of a non-first cell has no effect).
     - Conflict fallback priority inside cells (measured): `widowControl > keepNext > keepLines`.
   - **Modes 14, 12, 11 and absent `compatibilityMode`:** Word **ignores** `widowControl`, `keepLines`, and internal paragraph `keepNext` inside table cells completely (splitting greedily by line capacity). Body paragraphs outside tables still obey them in all modes.

6. **Row-level `keepNext` and explicit breaks in cells** · *confirmed in mode 15; likely in old modes (1 mode-11 miss in Exam 4)*.
   - Row-level `keepNext` is read **only from the first paragraph of column 0** (in all modes 11–15). It chains across rows and binds the last row of a table to the following body paragraph. A body paragraph before a table with `keepNext` binds to the table's first row/fragment (modes 11–14 move that body paragraph whole; mode 15 may split it).
   - Mid-page move: Word moves the first row of a `keepNext` chain off a mid-page position whenever `row + following keepNext rows + next row's first fragment` (or `+ POST` for the last row) does not fit the remaining page — **even if the whole chain exceeds a fresh page**.
   - Subsequent `keepNext` row below a complete (non-continuation) `keepNext` row on the same page: modes < 15 suppress pre-move and let it split; mode 15 suppresses pre-move only when that row itself fits the remaining space.
   - `<w:pageBreakBefore/>` moves the row to the next page **only when on the first paragraph of column 0** (all modes; ignored at page top, on later paragraphs, and in columns 1+).
   - `<w:br w:type="page"/>` anywhere inside a table cell is **ignored completely** (not even a line break; Word only splits the PDF text op at the break) in all modes.

---

## Row height constraints and vertical alignment

7. **`w:cantSplit`** · *confirmed (all modes)*.
   - Omitted `val`, `"1"`, `"true"` enable `cantSplit`; `"0"`, `"false"`, `"off"` allow splitting.
   - If the row fits a fresh page but not the remaining space on the current page, it moves whole to the next page.
   - **Row taller than a full page (major mode difference):**
     - **Mode 15:** if starting mid-page, moves to page 2 first, **then splits** (in-cell `widowControl`/`keepLines`/`keepNext` still apply).
     - **Modes 14, 12, 11:** if starting mid-page, moves to page 2, and **never splits** — it overflows the page (capped at max row height `tw(page_height_twips - 480)`, i.e. 15,360 twips = 6,400 dots on Letter; lines whose top is ≥ physical page height are omitted).

8. **`w:trHeight` (`atLeast` / omitted `hRule` / `exact`)** · *confirmed (10/10 lines exact in Exam 2)*.
   - Omitted `hRule` behaves identically to `atLeast`. Explicit `hRule="auto"` or `exact` with `val="0"` behaves as automatic.
   - **`atLeast`:**
     - Whole-row fit boundary: `y + off + max(H_full, hval) + mb + bb <= limit`. If content fits remaining space but `hval` does not, the whole row moves to the next page.
     - On split rows, `atLeast` applies **independently to each fragment**, clamped to available page content height `A`: `area = min(max(frag_content, hval), A)`.
     - **Old modes (< 15) available height:** `A_old = limit - y - mb - bb - max_cells(L(cand_top_i) + tw(top_margin_i))` uses the row's resolved candidate top border (`insideH`/cell top), whereas mode 15 uses the fragment's actual page-top border `off`.
   - **`exact`:**
     - **Never splits**, even when content > `hval` or `hval` > full page. Mid-page exact rows that don't fit (`y + hval + mb + bb > limit`) move whole to the next page (even if > full page, where they overflow).
     - Row advance is `hval + mb` (`hval` includes top border and top margin, leaving `mb` outside).
     - At a fragment start after a page break or repeated header, `exact` row height/area shifts by `exact_delta = off_fragment - off_candidate` when page-top border differs from `insideH`.
     - If `dots(hval - off) <= 0`, all text lines in the cell are omitted (1-twip verified). Otherwise all lines are emitted under a clip box.
     - Maximum height: mode 15 clamps to `tw(H_page - 480)` (15,360 twips on Letter) and omits horizontal bottom borders whose top ≥ physical page height; old modes clamp very tall exact rows to the page content limit and draw the bottom border at that limit.

9. **`w:vAlign` (`top`, `center`, `bottom`) across splits** · *confirmed in mode 15; old-mode over-page clamp needs narrowing*.
   - Applies on an unsplit row or on the **first fragment only** (including a row moved whole to page 2). Every continuation fragment is pinned to `top` (`shift = 0`).
   - Free space `free = max(0, area - cell_content_height)`; `center` shifts by `snap(free / 2)`, `bottom` by `free`.
   - In old modes (< 15), when `cantSplit` overflows the page due to `atLeast > page_area`, Word clamps the `vAlign="bottom"` area to the remaining page area; however, when an old-mode `cantSplit` row overflows due to tall **content** (no `atLeast > area`), Word aligns to the full overflowing row height (Round 7a clamped both, causing 6 Exam 4 regressions).

---

## Repeated header rows (`w:tblHeader`) and vertical merges (`w:vMerge`)

10. **Repeated header rows (`w:tblHeader`)** · *confirmed for basic rules; **partly open** for tight mode-15 multi-row interactions*.
    - Only consecutive initial rows starting at row 0 repeat; non-initial `tblHeader` rows and `w:val="0"` are ignored (all modes). Header-only tables and tall splitting headers do not self-repeat.
    - Repeated headers draw the table's `top` border at page top and resolve their bottom border against the body row below (header cell `tcBorders/bottom` wins over `insideH`).
    - **Old-mode continuation below repeated header:** in modes 14, 12, 11, a continued split row immediately below a repeated header uses its candidate top border (`insideH`/cell top) for `off`, not the page-top `top` border (10/10 `tall_row_3pages` in Exam 3).
    - **Non-`cantSplit` `atLeast` row:** header placement/repetition requires `off + max(first_legal_fragment_H, hval) + mb + bb`, not the full unsplit row height (confirmed in Round 7b).
    - **Tall `cantSplit` body row after header:** in mode 15, the header is suppressed on continuation pages of a `cantSplit` row unless `header_height + remaining_row_height <= fresh_area` (it does not require the following row to fit too); in old modes 14/12/11, the header repeats on page 2 above the overflowing tall `cantSplit` row.
    - **Open:** 3 mode-15 misses in Exam 4 (`POST14` on p14 vs p13; 1 `B1` row starting 1 page earlier; 1 repeated header drawn on p11 in Word that `predict.py` omitted).

11. **Vertically merged cells (`w:vMerge`) across breaks** · *likely (8/10 lines exact in Exams 3 and 4)*.
    - Spans are **not** kept together across page breaks. Merged text flows as one continuous line stream from the restart row's top across span rows/pages; overflow attaches to the last row of the span (expanding it and splitting across further pages if needed, unless the last row is `exact`).
    - Internal horizontal borders across the merged column are suppressed on the same page; page cuts draw table `bottom` / `top` borders across the merged column; vertical borders and cell shading continue seamlessly across all rows/pages of the span.
    - `vAlign` (`center`/`bottom`) applies within the first page's portion of the merged span (and on duplicate-prefixed re-emitted lines in mode 15); ordinary continuation pages reset to `top`.
    - **Open:** 2 remaining misses in Exam 4 (mode-15 `vAlign` shift of ~11.2 pt on a span with `exact 600` rows; mode-12 0.12–0.24 pt rounding diff on `G0R1`).

---

## Borders and shading at the page cut (and shared table-builder rules)

### At the page cut · *confirmed (all modes)*
- **Page-top horizontal border:** every row or split continuation starting at the top of a page (without a repeated header above it) draws the **table `top` border** (or per-cell `tcBorders/top`, including explicit `nil`), **not** `insideH`. The previous row's bottom border is not carried across the page break.
- **Page-bottom horizontal border:** every row or split fragment ending at the bottom of a page draws the **table `bottom` border** (or per-cell `tcBorders/bottom`), **not** `insideH`. Its layout thickness `L` enters the page-fit check.
- **Finished shorter cells on continuation pages:** still draw vertical borders, top/bottom page-cut borders, cell-box shading, and top/bottom shading bands (no content-box shading).
- **Suppressed borders in `vMerge`:** internal horizontal borders are omitted across merged columns on the same page, but page-bottom and page-top borders **are** drawn across merged columns at page breaks.

### Border and shading geometry (for the table builder) · *likely (shared from 5,760 lab PDFs; non-cut corners and 1-dot shading edges belong to the table builder)*
- **Conflict precedence (`cmp_border`):** compare `weight = sz × (2 if thick else 1)` (higher wins), then `thick > single`, then Word colour precedence (lower wins; measured standard colours: `black < red < blue < magenta < lime < gray < yellow < cyan < silver < white`, additive fallback `R + 2B + 4G`).
- **Asymmetric `tcMar/bottom` + mixed bottom borders · *likely (partly open)*:** for the last row before `POST`, Word advances by `max_i(mb_i + B_i)` rather than `max(mb) + max(B)`. For internal boundaries, Round 7d found an `extra = H - max(T, B_atmax)` adjustment when `insideH > 0` and an inherited-bottom cell has `mb_i < max mb`, which matched lab probes `Q93`–`Q96` but still had 4 misses in Exam 4 (see Unknowns).
- **Bottom border vertical placement:** for a fragment/table bottom with row max layout thickness `max_L` and max printed thickness `max_P`, all active bottom borders share top `y_top = dots(ybb + max_L) - max_P`, each with its own printed height `P_i`. Exception (empirical): `color="auto"` with zero top/bottom margins and active side borders uses `dots(ybb + L) - max(1, round_half_up(L))`.
- **Shading bottom band (`Kb` correction):** let `Lb, Pb` be the bottom border's layout/printed thickness (if a cell has explicit `tcBorders/bottom="nil"` at fragment bottom, shading falls back to table `bottom`). Define `Kb = dots(mb + Lb) - dots(mb)`; then `band_bottom = border_top - (Kb - Pb)`, `band_top = band_bottom - dots(mb)`.
- **Shading top band:** starts at `ceil(row_y) + P(top_border)` in mode 15 (`dots(row_y) + P(top_border)` in old modes).
- **Shading content box:** shifts vertically with `vAlign` (`dots(text_top + shift)` to `dots(text_top + shift + content_h)`), clipped to row content bottom in `exact` rows, and clipped to the cell box in old modes.
- **Vertical strips (mode 15 vs old modes):**
  - Mode 15: `x = round_half_up((g + ceil(B/2)) × 5/12) - ceil(P/2)` where `g = ml + indent + sum(widths[:j])`.
  - Old modes (14, 12, 11): `o_old = indent - max(first_left_mar, round_half_up(first_left_B / 2))`, grid position `tw(ml) + tw(o_old + sum(widths[:j]))`, using `dots_half_down - ceil(P/2)` on left/internal strips and `dots - ceil(P/2)` on the rightmost strip.
- **Corner junctions (table builder):** internal junctions follow `cmp_border` with ties to horizontal; outer junctions use colour precedence when style and size match, else vertical wins. Remaining rect-only misses in Exams 3–4 (15–19 of 60) are non-cut 1-dot/3-dot cell-box shading edges beside `sz=6/8/12` borders (especially `vMerge` and old modes) and mixed-colour per-cell `tcBorders` corners.

---

## Unknowns and handoff data (for a stronger model)

Every one of the 16 line misses in Blind Hidden Exam 4 (`seed=202604`) has a named cause:

1. **Old-mode `cantSplit` `vAlign="bottom"` over-clamp regression (6 of 16 misses: 3 in `headers_and_splits`, 2 in `cant_and_heights`, 1 in `tall_row_3pages`; modes 11, 12, 14; 0 page-break misses):**
   - *Data:* Round 7a clamped `vAlign="bottom"` to remaining page area on ALL overflowing old-mode `cantSplit` rows to fix 1 mode-11 `atLeast > area` case. That regressed 6 cases where old-mode `cantSplit` rows overflowed due to tall content (no `atLeast > area`) by 2–241 pt.
   - *Ruled out:* Unconditional clamping of `vAlign="bottom"` on all old-mode `cantSplit` rows. Narrowing the clamp strictly to `atLeast > area` should recover all 6.
2. **Asymmetric `tcMar/bottom` + mixed per-cell `tcBorders/bottom` (4 of 16 misses: `borders_margins_shading`, modes 15, 14, 12, 11):**
   - *Data:* Two cases still off by `0.48 pt` (4 dots, 0 page misses); two cases (`m14`, `m11`) shifted by `3.96–8.04 pt` with 1-line page spill after Round 7d added the `extra = H - max(T, B_atmax)` rule.
   - *Ruled out:* Independent `max(mb) + max(B)` (missed 3 Exam 3 docs by 4 dots); also the ad-hoc `extra = H - max(T, B_atmax)` formula breaks on some `m11`/`m14` `tcMar`+`tcBorders` combinations. Needs a clean first-principles model of per-cell bottom border/margin ownership in Word (the same interaction noted in `solo-table-rows.md` Q1).
3. **`tblHeader` tight mode-15 pagination (3 of 16 misses: `headers_and_splits`, mode 15):**
   - *Data:* (a) `POST` paragraph pushed to next page after a 13-page `tblHeader` + `atLeast` table (same 1-line `POST` miss seen once in Exam 2); (b) 1 case where `B1` started on p4 in Word vs p5 in `predict.py`; (c) 1 case where Word repeated `H0` on p11 while `predict.py` omitted it.
   - *Ruled out:* Requiring full unsplit row height for non-`cantSplit` `atLeast` rows; requiring the following row to fit on a `cantSplit` continuation page; disabling `cantSplit` via an ad-hoc `table_ignore_cs` flag. Needs a unified state machine for Word's header-repetition decision across `cantSplit` + `atLeast` + `keepNext` headers.
4. **`vMerge` edge cases (2 of 16 misses: `vmerge_breaks`, mode 15 and mode 12; 0 page-break misses):**
   - *Data:* Mode-15 span containing `exact 600` rows shifted `M0` by ~11.2 pt on page 1 (same `vAlign` area interaction with `exact` rows); mode-12 span had a 1–2 dot (`0.12–0.24 pt`) vertical rounding difference on `G0R1`.
   - *Ruled out:* Single-pass merge layout (Exam 1: 0/10); iterative layout reached 8/10 in Exams 3 & 4.
5. **Old-mode `keepNext` (1 of 16 misses: `multi_split_widow`, mode 11):**
   - *Data:* Mode 11 kept `R1C0P0` on p5 while `predict.py` moved it to p6 (`multi_split_widow` reached 9/10 overall and 100% in mode 15).
   - *Ruled out:* Disabling chains > fresh page (`disabled_kn`). Mode-11 multi-row `keepNext` chaining still has 1 boundary case left.

## Out of scope (refused by `predict.py`, with web DOCX impact)

Counts are out of 613 web DOCX files in `quire-corpus/web` (287 contain tables):
- **Floating tables (`w:tblpPr`):** 48 docs (7.8% of web DOCX; 16.7% of table docs).
- **Nested tables (`w:tbl` inside `w:tc`):** 16 docs (2.6%).
- **Multi-column sections with tables (`w:cols/@num > 1`):** 13 docs (2.1%).
- **Footnotes inside tables (`w:footnoteReference`):** 4 docs (0.7%).
- **Other areas (refused):** `gridSpan` (127 docs, 20.7%), autofit tables, `tblCellSpacing` (3 docs, 0.5%), `textDirection` (8 docs, 1.3%), compound/dotted/dashed/wave borders, RTL tables, per-cell `tcBorders` left/right overrides, tabs/fields/pictures/lists inside cells.
