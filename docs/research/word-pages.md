# How Word lays out pages

Exact rules for how Microsoft Word lays out pages, headers, footers, sections, page numbering, document grids, footnotes, endnotes, facing-page margins, gutters, vertical alignment, and page breaks near tables and inline pictures. Organized into **separately buildable parts**, ordered by how many real documents use them (counted across 612 web DOCX in `quire-corpus/web` and 1,667 LibreOffice DOCX in `quire-corpus/lo`).

- **Reference environment:** [Word 16.0.20729, Windows 26300, Microsoft Print to PDF, 600 dpi](../reference-environment.md), native PDF export, tolerance 0.006 pt. Synthetic DOCX only.
- **Prerequisites:** Use [plain text](word-text.md) (`crates/quire-place` / `wordtext.py`) for glyph placement, line breaking, line boxes, paragraph spacing collapsing (rule 13), baseline placement (rule 14), and plain-text page breaks with widow/keep rules (rules 15–17). Paragraph borders and shading are **already built and merged** in `crates/quire-layout/src/flow.rs` (noted below where they affect header/footer height).
- **Units:** `tw(t)` converts twips to points rounded to 1/4096 pt (`1 dot = 1/600 in = 0.12 pt = 2.4 twips`). `dots(v)` rounds half-up to whole printer dots. `f32` is IEEE-754 single precision.
- **Executable model and lab fixtures:** `quire-corpus/sweep/own-pages/lab/predict.py` (standalone DOCX-to-JSON predictor; all function citations below refer to this file). Synthetic Word `.docx` / `.word.pdf` reference pairs live in `quire-corpus/sweep/own-pages/lab/in/` (plus read-only `quire-corpus/sweep/phase3-pages/in/nt0..nt135` for notes).

---

## Verification summary

Independent hidden exams (predictions saved before Word printed them; never seen by the measurer; compatibility modes 15, 14, 12, and 11 mixed throughout):

| Exam | Seed | Group | Docs exact (lines & rects) | Lines exact | Rects exact | Refused |
| --- | ---: | --- | --- | --- | --- | ---: |
| Exam 1b (Q1–Q4) | 1002 | mixed | 30/33 | **33/33** (2,622/2,622) | 30/33 (372/400) | 3 |
| Exam 2b (Q1–Q6) | 2002 | mixed | 29/34 | 30/34 (1,898/1,960) | 32/34 (203/232) | 2 |
| Exam 4 (Q1–Q9) | 4001 | realistic `common` | 25/30 | 25/30 (1,536/1,559) | **30/30** (83/83) | 0 |
| Exam 4 (Q1–Q9) | 4001 | stressed `rare` | 4/8 | 4/8 (463/587) | 5/8 (28/34) | 2 |
| Exam 5 (Q1–Q10) | 5001 | realistic `common` | **30/30 (100%)** | **30/30** (1,576/1,576) | **30/30** (255/255) | 0 |
| Exam 5 (Q1–Q10) | 5001 | stressed `rare` | 5/7 | 6/7 (535/544) | 6/7 (34/37) | 3 |
| **Final exam (Q1–Q10)** | **6002** | **realistic `common` (64)** | **60/62 (96.8%)** | **61/62 (98.4%)** (3,281/3,296) | **60/62** (468/473) | 2 |
| **Final exam (Q1–Q10)** | **6002** | **stressed `rare` (16)** | **9/10 (90.0%)** | **9/10** (755/774) | **9/10** (75/76) | 6 |

**Named causes of all 3 misses in final exam seed 6002 (69/72 predicted docs exact overall, 0 errors):**
1. `h_all_common_007` (common, lines 100% exact): 1-dot (0.12 pt) fractional-footer `pBdr` bottom-border rounding residual (already built in `crates/quire-layout/src/flow.rs`).
2. `h_all_common_062` (common, mode 11, footnotes): a 2-line `widowControl=1` body paragraph whose line 2 carries a new footnote reference on a page that already holds footnotes; Word moved the paragraph + new note to the next page (regular separator), whereas `predict.py`'s mode `< 15` deferral check left the paragraph on page 1 because the *existing* footnote block fit under line 2.
3. `h_all_rare_015` (rare, mode 12, `docGrid:lines` + 3 stacked footnotes): 1 dot (0.12 pt) accumulated per footnote (`+0.36/+0.24/+0.12 pt` for FN1/FN2/FN3) from `after=40` twip rounding across stacked grid-snapped footnotes.

---

## Foundation: paper size, orientation, and PDF scale

*Web frequency: 100% (A4 70%, Letter 23%, landscape 6%, perturbed sizes 10%).*
*`predict.py`: `select_form`, `_form_dims`, `PDFPage`.*
*Lab docs: `q1_letter*`, `q1_a4*`, `q1_legal*`, `q1_a5*`, `q1_11910_16840*`, `q1_11900_16840*`, `q1_12220_15800*`, `q1_a4_badland`, `q1_letter_badland`.*

- **MediaBox** · *confirmed* (modes 15, 14, 12, 11). Use `pgSz/@w` and `pgSz/@h` as written; `w:orient` never swaps them. MediaBox starts at `(0, 0)` with extent `0.12 × dots(tw(w))` by `0.12 × dots(tw(h))` pt.
- **Damaged geometry** · *measured* (Word 16.0.20729, mode 15): `pgSz` wraps to 16 bits (999999 → 16959 twips, 65536 → 0), then width clamps to 144–31680 twips (0.1–22 in) and height to at least 144 (65280 high prints 3264 pt). `pgMar` wraps to signed 16 bits: top/bottom keep the magnitude as an exact margin (65280 → 256, 66000 → 464), other sides floor at zero (left 66000 → 464; negative left margins fail to export in Word). Margins leaving no text area still print, one line per page. Quire replaces these values on reading; healthy documents are unchanged.
- **PDF page scale** · *confirmed* on Letter, A4, Legal, A5, web-perturbed sizes (`11910×16840`, `11900×16840`, `12220×15800`, A4 ± 15 twips), and contradictory `orient`. Scale each axis independently with actual page extent `D` dots and printer form `(N dots, M whole mm)` (swap width/height pairs for landscape):

  | Form | Portrait width `(N, M)` | Portrait height `(N, M)` |
  | --- | --- | --- |
  | Letter | `5100, 216` | `6600, 279` |
  | A4 | `4961, 210` | `7016, 297` |
  | Legal | `5100, 216` | `8400, 356` |
  | A5 | `3496, 148` | `4961, 210` |

  1. `r = 100 M / N`; `q = round((D − 1) × r)`.
  2. `scale = f32(f32(5 D / q) × f32(r))`.
  3. Multiply dot position `d` by `scale` in `f32`, round to 1/16, round half-up to integer `u`.
  4. Write `0.024 × u` across and `0.024 × (5 D − u)` vertically as exact thousandths (46505 units is `1116.12` on Tabloid, not five-significant-digit `1116.1`; issue #17).
- **Form selection:** Perturbed standard sizes keep their base printer form. When `w:orient` contradicts `w > h`, Word selects the **Letter** form rotated to the stated `w:orient`, regardless of actual dimensions.
- **Unknown:** Printer form selection for arbitrary far custom paper sizes (e.g. `12000×16200` picks a height ratio matching Legal/Executive rather than nearest Letter; affects 40/612 web, 244/1,667 LO docs).

---

## Part 1: Headers and footers — position, height, body push, and section inheritance

*Web frequency: footer 43.5%, header 40.7%, multi-para 17%, `titlePg` 13.2%, `footer > bottom` 12.3%, empty parts 11.9%, inheritance 11.9%, `header > top` 10.1%, header/footer table 5.6% / 2.9%, `evenAndOddHeaders` 2.1%.*
*`predict.py`: `_story_layout`, `_page_story_refs`, `_make_page`, `layout_paragraph_blocks`, `layout_table`, `DocCtx._load_sections`.*
*Lab docs: `e_*`, `m_*`, `q2*`, `q3_*`, `ty_*`, `st_tables_m*`, `r2a_tbl_*`, `r2t_*`.*

### 1.1 Measuring a running story (*confirmed*, modes 15, 14, 12, 11)
- Measure header and footer stories as ordinary paragraphs and inline fixed tables using [plain text](word-text.md) line boxes (all fonts, sizes, `auto`/`multiple`/`atLeast`/`exact` line spacing, alignment, indents).
- Include the first paragraph's `before`, the last paragraph's `after`, and explicit empty paragraphs. Collapse spacing between adjacent paragraphs with `max(prev_after, next_before)`. A trailing table adds no phantom paragraph.
- **Empty parts vs omitted references** (*confirmed*): An explicit empty part (`<w:hdr><w:p/></w:hdr>` or `<w:ftr><w:p/></w:ftr>`) is a real story: its empty paragraph takes its default/explicit line height (e.g. Calibri 11 single ≈ 13.46 pt) and spacing, and pushes the body when `header > top` or `footer > bottom`. An omitted reference (or missing selected story) draws nothing and does **not** push the body.
- **Paragraph borders and shading inside headers/footers** (*already built and merged in `crates/quire-layout/src/flow.rs`*): Top and bottom `w:pBdr` add layout height `space_pts + (sz / 8)` pt in exact dots (top border pushes the first line down; bottom border adds height below the last line before `after`), which counts in header/footer story height and body push. Left/right borders and `w:shd` do not change story height. Shading is emitted per line box (excluding added `atLeast` space above, per rule 21 highlights); consecutive identical `w:pBdr` paragraphs merge. *(Residual unknown: 1-dot bottom `pBdr` y rounding at fractional footer offsets such as `F=710..730`.)*
- **Inline fixed tables in headers/footers** (*confirmed* for full 6-side single or all-`none` borders):
  - Cell horizontal text placement matches `wordtext.cell`: mode 15 offsets by the first cell's left margin (default 108 twips) + half border; modes 14, 12, and 11 shift the table left so the first cell's text aligns with the left margin.
  - Table story height = sum of row heights + `tw(round(sz × 2.5))` bottom border.
  - Border y: top border at `dots(row_top)`; outer/bottom row boundary at `dots(boundary + tw(Btw)) − floor(sz × 25 / 24)` dots.

### 1.2 Position and body push (*confirmed*, modes 15, 14, 12, 11)
- Header top: `header_top = tw(pgMar/@header)`.
- Footer top: `footer_top = tw(page_height − pgMar/@footer) − footer_height` (**subtract before snapping** to 1/4096 pt).
- Body top:
  - If `pgMar/@top ≥ 0` and a header story exists (even empty): `max(tw(top), header_top + header_height)`.
  - If `pgMar/@top < 0`: `tw(abs(top))` (header ignored, allowing overlap). At `top = 0`, the header still counts.
- Body bottom:
  - If `pgMar/@bottom ≥ 0` and a footer story exists (even empty): `min(tw(page_height) − tw(bottom), footer_top)`.
  - If `pgMar/@bottom < 0`: `tw(page_height) − tw(abs(bottom))` (footer ignored). At `bottom = 0`, the footer still counts.
- No extra clearance between header/footer and body.

### 1.3 Variant selection and multi-section inheritance (*confirmed*, modes 15, 14, 12, 11)
- **Selection priority** on each page:
  1. `first` if `sectPr/titlePg` is on AND this is the section's first content page;
  2. else `even` if `settings/evenAndOddHeaders` is on AND logical page number is even;
  3. else `default`.
- **Missing selected reference draws nothing (blank)** — Word does **not** fall back to `default`.
- **Independent per-type inheritance:** `default`, `first`, and `even` references inherit independently from the previous section when omitted. Specifying `default` in section $k$ does not clear an inherited `first` or `even`. Providing an empty part breaks inheritance (and section $k+1$ inherits that empty part).
- `titlePg` itself is per-section and is **not** inherited; however, if a later section sets `titlePg` and omits its `first` ref, it inherits any `first` ref from an earlier section.
- Unused `even` refs are ignored when `evenAndOddHeaders` is off. Fields in inherited stories evaluate for the current page's section.

---

## Part 2: Section breaks, page numbers, fields, and blank sheets

*Web frequency: `PAGE` field 30.2%, `pgNumType/@start` 12.4%, multi-section 12.7% (3+ sections 7.4%), `NUMPAGES` 8.2%, `nextPage`/omitted break 7.8%, `continuous` break 5.9%, margin/paper changes across breaks 5.2% / 2.3%.*
*`predict.py`: `layout_document`, `_paper_key`, `format_page_number`, `field_value`, `roman_num`, `letter_num`.*
*Lab docs: `q4*`, `q4b_*`, `fx1*`, `ty_*`, `r2j_*`, `r2m_*`, `st_fields_blanks_m*`.*

### 2.1 Section break types and shared continuous pages (*confirmed*, modes 15, 14, 12, 11)
- Break type is `sectPr/type/@val` on the **incoming** section (`omitted` = `nextPage`).
- An empty section-break paragraph (`<w:p><w:pPr><w:sectPr>...</w:sectPr></w:pPr></w:p>`) consumes no line or spacing (see Part 6 for the mode-15 post-table exception).
- A `continuous` break shares the current page **iff** `(w, h, orient)` matches the outgoing section exactly (even a 1-twip change forces a new page) AND in modes `< 15` the outgoing section's last page contains no footnote content (see Part 4).
- **On a shared `continuous` page:**
  - Text continues below the outgoing section's last line with paragraph spacing collapsed normally (`max(prev_after, next_before)`).
  - Incoming left/right margins apply immediately; outgoing top/bottom margins and header/footer stories, distances, and fields remain for the shared page; incoming ones take effect on the next page.
  - The shared page counts as the first page of **both** sections (so the incoming section's `titlePg` first story is skipped).
  - `keepNext` on the last paragraph of the outgoing section does **not** cross a section break; `pageBreakBefore`, `keepLines`, and `widowControl` on the incoming section's first paragraph are honored normally.
- **Space before on a new section's first page** (*confirmed*, all modes): When a new section starts on a new page (`nextPage`/omitted, `oddPage`, `evenPage`, or non-shared `continuous`), Word collapses the first paragraph's `before` against the outgoing section's last paragraph `after` (`net = max(before_new − after_prev, 0)`) and **keeps** `net` at the top of the new page (unlike an automatic break within a section, which drops `before`).

### 2.2 Page numbering, parity blanks, and fields (*confirmed*, modes 15, 14, 12, 11)
- **First section:** `evenPage` starts logical numbering at `2` (no leading blank sheet); `oddPage` starts at `1`.
- **Subsequent sections:** Let `parity_sensitive = settings/evenAndOddHeaders OR settings/mirrorMargins`.
  - Compute `v = pgNumType/@start` if set, else `prev_logical + 1`. For `oddPage`/`evenPage`, increment `v` by 1 if needed to match the requested parity.
  - **Non-shared break:** if `v % 2 == prev_logical % 2`, insert one completely blank physical sheet (incoming section's MediaBox, no headers/footers) — **except** when `pgNumType/@start` is explicit and `parity_sensitive` is false, in which case the blank is suppressed.
  - **Shared continuous break:** insert no blank. Without explicit `start`, continue numbering. With explicit `start`, the next sheet after the shared sheet uses `start + 1` when `parity_sensitive` is false, or `start` (incremented by 1 if its parity matches the shared sheet) when `parity_sensitive` is true.
- **Fields:**
  - `PAGE` formats using `pgNumType/@fmt`: `decimal`, `lowerRoman`, `upperRoman`, `lowerLetter`, `upperLetter` (*confirmed* all modes).
  - `NUMPAGES`, `SECTIONPAGES`, and `SECTION` are always decimal. `NUMPAGES` counts physical sheets including parity blanks; `SECTIONPAGES` counts content pages of the section excluding parity blanks and endnote-only continuation pages (shared continuous pages count in both sections); `SECTION` is 1-based.
  - *Unconfirmed:* `SECTIONPAGES` when a section ends with a footnote-only continuation page (observed excluded in 1 rare hidden doc `h_all_rare_010`, not probed systematically).

---

## Part 3: Document grid (`w:docGrid`)

*Web frequency: inactive `docGrid` with `linePitch` 77.6%; active `type="lines"` 5.1%, `linesAndChars` 0.5%, `snapToGrid="0"` 1.5%, `beforeLines`/`afterLines` 1.1% (34 web / 31 LO active-grid docs).*
*`predict.py`: `_grid_info_from_props`, `make_box_from_line`, `build_section_flow`.*
*Lab docs: `g1_*`–`g8_*`, `mg_*`, `rg_*`, `r5b_*` (204/204 non-beneathText exact).*

- **Activation** (*confirmed*, modes 15, 14, 12, 11): Omitted `docGrid`, omitted `type`, or `type="default"` has **zero** vertical grid effect, and its `linePitch` is ignored even for `beforeLines`/`afterLines` (which use 240 twips per 100). Active vertical grids are `type="lines"`, `linesAndChars`, and `snapToChars` (vertically identical when `charSpace` is 0 or absent). Active grid missing `linePitch` uses natural whole-dot line height and 240-twip pitch for `beforeLines`/`afterLines`.
- **Line box geometry when `snapToGrid` is on (default)** (*confirmed*, modes 15, 14, 12, 11):
  - Lower pitch to whole 1/4096-pt units: `V = 4096 × 0.12`; `P = floor(linePitch × 204.8 + 1e-9) / V` dots.
  - Let `A = dots(ascent + gap)`, `D = dots(descent)`, `H = A + D`.
  - `lineRule="exact"`: ignores the grid entirely.
  - `lineRule="auto"`: `k = max(1, ceil(H / P))`. If `k == 1`, slot height `S = P × (line / 240)`; if `k ≥ 2`, `S = k × P` (the `line / 240` multiplier is ignored). Natural line is centered in `S`: baseline offset `= (S − H) / 2 + A`, passed via exact 1/4096-pt ascent/descent/extra into `wordtext.baseline`. Snap total line advance down to whole 1/4096-pt units: `advance = floor(S × V + 1e-7) / V`.
  - `lineRule="atLeast"`: `base = k × P`; `S = max(base, line / 2.4)` dots (not rounded up to another grid multiple). Extra `S − base` is added **above** the baseline: offset `= (base − H) / 2 + A + (S − base)`.
- **`w:snapToGrid w:val="0"`** (*confirmed*): Opts that paragraph out to normal natural line boxes. Grids apply per line box (not to a fixed page-wide baseline lattice), so following snapped paragraphs resume directly below.
- **`beforeLines` / `afterLines`** (*confirmed*): Pitch is `linePitch` on an active vertical grid with positive `linePitch`, else **240 twips**. Converted by `floor(value × pitch / 100)` twips. Non-zero `beforeLines`/`afterLines` overrides `before`/`after`; `0` falls back to `before`/`after`. Collapses normally (`max(prev_after, next_before)`).
- **Story scope** (*confirmed*): Headers, footers, and footnote/endnote separator paragraphs **ignore** the section line grid (headers/footers still honor `beforeLines`/`afterLines` using the 240-twip pitch). Footnote and endnote body paragraphs **snap** to their owning section's grid (and honor `snapToGrid="0"`). Shared continuous pages apply each section's own grid to its own lines.
- **Unconfirmed / refused:**
  - Non-zero `charSpace` (horizontal character grid) — refused (17 web / 183 LO docs).
  - `linesAndChars` / `snapToChars` horizontal line-width snapping on centered/right-aligned paragraphs even when `charSpace="0"` (observed shifting centered/right lines left in rare hidden docs; unconfirmed, affects 3/612 web docs).

---

## Part 4: Footnotes, then endnotes

*Web frequency: footnotes 4.7% (29 web / 46 LO), multi-para notes 1.5%, long/splitting notes 1.3%, endnotes 0.3% (2 web / 12 LO), `beneathText` with footnotes 0 web / 1 LO.*
*`predict.py`: `_strike_metrics`, `_get_sep_spec`, `build_note_items`, `_note_item_boxes`, `_note_fit_parts`, `_choose_note_prefix`, `_render_note_block`, `_reconcile_shared_footnotes`, `_place_endnotes`, `sup_effective_size`, `sup_raise`.*
*Lab docs: `phase3-pages/in/nt0..nt135` (136/136 exact); `own-pages/lab/in/n*`, `en_*`, `mx_*`, `c_*`, `cs*`, `cx*`, `dx*`, `sup2_*`, `mxf_*`, `fn_cont_cap`, `en_cont_cap`, `r5fix2*`.*

### 4.1 Property resolution asymmetry (*confirmed*, modes 15, 14, 12, 11)
- `settings.xml/footnotePr`: Word **ignores** `pos`, `numFmt`, `numStart`, and `numRestart`; only the separator ID references (`<w:footnote w:id="-1"/>`, `id="0"`) matter. Footnote `pos`/`numFmt`/`numStart`/`numRestart` come from **`sectPr/footnotePr`** (per-section, not inherited; defaults `pageBottom`, `decimal`, `1`, `continuous`).
- `settings.xml/endnotePr`: `pos` (`docEnd` default, `sectEnd`) comes from **`settings.xml`** (`sectPr/endnotePr/pos` is ignored); endnote numbering (`numFmt`, `numStart`, `numRestart`) comes from **`sectPr/endnotePr`** (defaults `lowerRoman`, `1`, `continuous`).

### 4.2 Separators (*confirmed*, modes 15, 14, 12, 11)
- Custom separator (id `-1`) is used only when referenced in `settings.xml`; otherwise Word uses a built-in default separator in the document default font/size (Calibri 11, single auto).
- Regular separator rule width = **1200 dots** (144 pt) starting at effective left margin; separator `before` is ignored, `after` adds space below the separator. Text after `<w:separator/>` starts at `x + 1200`.
- Rule geometry from separator run font's OS/2 strikeout metrics:
  - `thickness = round(yStrikeoutSize × size / 2048 / 0.12)` dots.
  - `rule_bottom = baseline + round((yStrikeoutPosition − yStrikeoutSize) × size / 2048 / 0.12)` dots.
- **Mode difference for separator `auto` height:** mode 15 uses only the separator run's font metrics; modes 14, 12, and 11 use `max(run_single, pmark_single)` for `auto` single height (`baseline ascent = max_single − run_desc`; multiple `k` adds `(k − 1) × pmark_single`). `exact` and `atLeast` ignore the paragraph mark.
- **Continuation separator (id `0`):** For footnotes, **mode 15 uses the regular separator** (ignoring id `0`), while **modes 14, 12, and 11 use `continuationSeparator`** spanning full text width (`area_w`). For endnotes, **all modes** use `continuationSeparator` at full text width.

### 4.3 Numbering and superscripts (*confirmed*, modes 15, 14, 12, 11)
- Numbered in reference order: `displayed = seq_in_scope + numStart − 1`. Formats: `decimal`, `lowerRoman`, `upperRoman`, `lowerLetter`, `upperLetter`, `chicago` (`* † ‡ §`).
- Superscript effective size: `floor(main_half_points × 0.65 + 0.49)` half-points for Arial, Calibri, Times New Roman; **0.60** for Aptos.
- Advances of superscript note mark/ref runs use native widths at the effective em, letter by letter without kerning between them (measured in Word: Arial 14 pt's mark "11" takes 42 dots a digit, as "12"–"22" do, not the kerned 36); preceding text runs use `wordtext.advances` window-corrected widths. A leading space in the run immediately after `<w:footnoteRef/>`/`<w:endnoteRef/>` is omitted from the emitted text op while advancing the visible text `x`.
- Superscript does not alter line height/ascent/descent. Exact raises in dots are tabulated in `SUP_RAISE` for Arial, Calibri, Times New Roman, and Aptos (8–20 pt; other font/size combos refused — no general formula found).

### 4.4 Footnote pagination and splitting (`pageBottom`, *confirmed* with noted mode-11/12 residuals)
- Notes stack bottom-anchored above `body_bottom` (after footer push) in reference order under one separator.
- Body lines must fit above the reserved footnote top; body `widowControl`/`keepLines`/`keepNext` apply normally.
- Long notes split across pages respecting note `keepLines` and `widowControl` (deferring a 1-line orphan first split when capacity allows `≥ 2` lines; a split paragraph reserves its `after` for body fit while visually ending at the last placed line).
- **Before Word 2013** the last line of a split note on a page need only fit its ascent and descent, not its trailing leading, as a body or endnote line does; the part on the page then ends flush with the bottom margin, shifting up by that leading when it alone ran past. **In mode 15 the whole line has to fit.** Confirmed by 288 cases printed on 1 January 2027, one long note under a body that grows in steps of 1.15 pt (Arial, Calibri, Cambria and Times New Roman 10 pt at 240, 259 and 300): all 144 in mode 14 and all 144 in mode 15. A continuation notice below the notes is unchecked.
- **Notes in columns, mode 15 (measured in 20 prints on 1 January 2027, two and three columns):** one separator, at the first column, over one note area at the foot of the page. The notes flow through the area's columns in order as one stream (what goes on from the page before first, then the page's notes in reference order), splitting inside a note where widow control allows (at least two lines of a paragraph on each side) and never inside a paragraph kept together. The area is as tall as its tallest column when the stream is balanced across the columns to nearly the same height, the earlier columns the taller where that leaves the tallest the same; the last column is not always the shortest. Every column of text ends above the area, whichever column refers to the notes, so a reference in a later column moves text in the first. On the last page, where the text may end in the first column, the notes still use all the columns. One separator per column is what Word does before 2013.
  - *Page fill:* where keeping room for the last note whole pushes its reference off the page, Word keeps the reference and splits the note, filling the largest area that keeps it (measured in 40 further random prints, short and long notes in two and three columns: on split pages the area as drawn is between the smallest holding the head of the last note and the one holding it whole, nearer the latter, and the reference is at the end of the page's text, with at most two lines after it). Only where even the head of the note does not fit in an area that keeps the reference does the reference go on to the next page with its note whole and the page keep the smaller area (measured: a two-line last paragraph whose five-line note would have raised the area into the first column's text). Long notes that run over go on to the next page, balanced there under the regular separator. The text-column distribution on a full page is not yet pinned down. Unequal columns, notes beneath the text, and a section that starts in columns part-way down a page are unchecked.
  - *Very long notes (measured 1 January 2027, exact-line probes and the shared random lab):* a note longer than a page still keeps its reference on the page where it is referred to and splits, filling the largest area that keeps the reference, even when earlier notes on the page are whole in the area and later references a full page of text would reach go on to the next page; the note that splits is the first that makes the whole area taller than the page. The rest goes on balanced under the regular separator, with a line or two of text at the top of pages that are nearly all notes. Balancing alone is the widow-constrained optimum: with exact line heights and no space after, notes of 9, 5, 4 and 4 lines in three columns take an 8-line area, one 51-line note takes 17, and 2 and 5 lines in two columns take 4, in isolation and under a full page of text. In random documents with space after and proportional line spacing the area is sometimes one note line taller than that optimum, with the notes filled to the taller height rather than rebalanced to the minimum; what grows it is not yet pinned down. Where the reference is in the first paragraph, Word's area is two note lines shorter than the largest that keeps the reference, and the reference paragraph is not split a line to a column; the exact minimum text height there is unchecked.
- **Continuous section breaks:** Modes 14, 12, and 11 do **not** share a continuous page when the outgoing section's last page has footnote content (earlier-page footnotes still allow sharing); mode 15 shares normally, combining footnotes from both sections under one separator (`_reconcile_shared_footnotes`).
- *Known residuals / unconfirmed:*
  - Mode 11 edge case (`h_all_common_062`): a 2-line `widowControl=1` body paragraph referencing a new note on a page with existing notes when 0 lines of the new note fit.
  - Mode 12 stacked grid-snapped footnotes (`h_all_rare_015`): 1-dot per-note `after` rounding drift.
  - `pos="beneathText"` footnotes (0 web / 1 LO docs) — **refused / unconfirmed**.
  - Non-`top` `vAlign` with footnotes or endnotes (0 web / 0 LO docs) — **refused / unconfirmed**.

### 4.5 Endnotes (`docEnd`, `sectEnd`, `noEndnote`, *confirmed*, modes 15, 14, 12, 11)
- Appended immediately below the scope's last body line (`docEnd` at document end, `sectEnd` at section end; `sectPr/noEndnote` defers `sectEnd` endnotes to document end). Moves to a new page if no legal fragment fits below the body.
- **Continuation capacity exception:** Endnote continuation pages (after ≥ 1 endnote line was already placed) allow notes to fill the full body height **without subtracting the continuation separator height** (`avail = ph + sep_height + sep_after`), visually overflowing `body_bottom` by the separator height.
- Endnote-only continuation pages are excluded from `SECTIONPAGES` while counted in `PAGE` and `NUMPAGES`.
- *Unknown:* Endnote `numRestart="eachPage"` printed literal `8` in Word for synthetic probes (`en_restart_page`; 0 web / 0 LO docs).

---

## Part 5: Facing-page margins, gutter, and vertical alignment

*Web frequency: `rtlGutter` 1.6%, `mirrorMargins` 0.3% (10 LO), `gutter > 0` 0.2% (5 LO), `gutterAtTop` 0.2% (3 LO), `vAlign != top` 0.2% (4 LO).*
*`predict.py`: `_pp_landscape`, `_gutter_vertical`, `_gutter_bottom`, `_section_h_margins`, `layout_document` (vAlign pass).*
*Lab docs: `r2q5*`, `r2e_*`–`r2m_*`, `r2q6*`, `vb_*` (100% pass in Exams 2b, 3, 4, 5, 6002).*

### 5.1 Gutter and mirrored margins (*confirmed*, modes 15, 14, 12, 11)
- Combine margin and gutter in twips **before** converting to dots: `dots(tw(margin + gutter))`. Body, headers, footers, and footnotes share the same effective horizontal margins on each page.
- **Vertical vs horizontal gutter (mixed-orientation binding spine):**
  - Classify section orientation by `pgSz/@orient` when present, else `w > h`. Let `mismatch = (section_landscape != first_section_landscape)`.
  - Gutter is **vertical** iff `settings/gutterAtTop XOR mismatch`:
    - Same orientation + `gutterAtTop`, OR portrait-first → landscape without `gutterAtTop`: **top gutter** — body top becomes `max(tw(t + g), header_bottom)` (for `t ≥ 0`) or `tw(abs(t) + g)` (for `t < 0`). Header top (`H`) and footer position are unchanged.
    - Landscape-first → portrait without `gutterAtTop`: **bottom gutter** — body bottom decreases by `g`.
    - Vertical gutter suppresses horizontal `mirrorMargins`, `rtlGutter`, and `evenAndOddHeaders` gutter swapping (margins stay `l / r`).
  - Otherwise gutter is **horizontal** (parity follows **logical page number**, never physical sheet index):
    - Default: `l + g / r` (with `rtlGutter`: `l / r + g`).
    - `evenAndOddHeaders` ON, `mirrorMargins` OFF: base `l / r` do **not** swap, only `g` alternates by logical parity (odd `l + g / r`, even `l / r + g`; reversed with `rtlGutter`).
    - `mirrorMargins` ON: odd `l + g / r` (or `l / r + g` with `rtlGutter`), even `r / l + g` (or `r + g / l` with `rtlGutter`).
- `mirrorMargins` enables the same blank-sheet and shared-continuous-restart parity rules as `evenAndOddHeaders` (Part 2.2).

### 5.2 Vertical alignment (`sectPr/vAlign`, *confirmed* without notes/tables/pics, modes 15, 14, 12, 11)
- Per-section, not inherited (defaults to `top`). Operates inside `[body_top, body_bottom]` without moving headers/footers.
- Content height includes first `before`/top border, collapsed spacing, empty paragraphs, trailing multiple-spacing extra, and last `after`/bottom border. `free = body_bottom − content_bottom`.
- `center`: shift body lines by `free / 2` in exact 1/4096-pt units before baseline rounding. `bottom`: shift by `free`.
- `both` (justified): divide `free` equally across the `n − 1` gaps **between paragraphs** (`free / (n − 1)` exact; never between lines inside one paragraph). Single-paragraph pages stay `top`. Applies independently on every page including last pages and manual-break pages.
- **Continuous breaks (full 4×4 matrix, 32/32 exact `vb_*`):**
  - Shared page: `both` if **any** contributing section has `both`; else if all agree, that value; else `top`.
  - Non-shared last page of section $k$ before a `continuous` break to $k+1$: if $v_k = v_{k+1}$, keep $v_k$; else `both` if either is `both`, else `top`.

---

## Part 6: Page breaks near tables and inline pictures

*Web frequency: `<w:br type="page"/>` after/before table 2.1% / 2.0%, `keepNext` before table 0.8%, `keepNext` before/on picture para 0.8% / 0.3%, `continuous` break after table 0.7%.*
*`predict.py`: `prepare_table_rows`, `_place_table_row_on_page`, `_table_border_rects_fragment`, `_analyze_para_page_breaks`, `_split_mid_page_break_para`, `_paginate_section`, `build_section_flow`.*
*Lab docs: `q10t*`, `q10i*`, `q10mix_*`, `r5fix1*` (158/158 Q10 + 24/24 fix exact; 0 Q10 misses in Exams 5 & 6002).*

### 6.1 Non-splitting fixed body tables (*confirmed*, modes 15, 14, 12, 11)
*(Row-internal splitting is owned by `own-row-splits` and refused here.)*
- Rows are atomic; breaks occur between rows. Each page fragment draws its own top/bottom borders.
- **Row fit:** fits if `cursor + row_advance + bottom_border ≤ body_bottom`, where `bottom_border = snap(round(sz × 2.5) / 2.4)` dots (0 if borderless). Interior row boundary y uses `dots(boundary)`; fragment outer bottom uses `dots(boundary + tw(Btw)) − width_dots`.
- **Spacing:** Preceding paragraph `after` advances table top (not carried if table moves to a new page); following paragraph `before` applies after the table bottom border (does not collapse with preceding `after`; dropped if following paragraph breaks to next page in all modes).
- **`keepNext` before a table:** Keeps the preceding paragraph with the **first table row only**, not the whole table. In modes `< 15`, a multi-line `keepNext` paragraph only moves whole if **all** of it fitted (rule 17); otherwise it splits across the break.
- **Explicit page breaks:** `pageBreakBefore` on row 1 cell 1 para 1 starts the table on a new page (ignored at document top). `<w:br w:type="page"/>` at paragraph start behaves like `pageBreakBefore` (mode 15 drops `before`, modes `< 15` keep it); at paragraph end or in an empty break paragraph, next block drops `before` in all modes and the empty break paragraph takes 0 height.
- **`continuous` break after a table:** Mode 15 keeps the empty break paragraph's natural line height (~13.44 pt) if it fits on the table's page (discarding it if it overflows); modes `< 15` give it 0 height.

### 6.2 Inline picture-only paragraphs (*confirmed*, modes 15, 14, 12, 11)
*(Floating/anchored pictures and inline text+picture internals are owned by `own-images` and refused here.)*
- Height in twips = `floor(cy_EMU / 635)`.
- `exact` ignores picture height; `atLeast` uses `max(picture_height, requested)`.
- `auto` (`k = line / 240`, object descent 0):
  - `k > 1`: ascent = `h`, extra below = `t × (k − 1)`, total = `h + extra`; **page fit excludes `extra`** (checks `before + h`).
  - `k ≤ 1`: height/ascent = `h + t × (k − 1)`, no extra below.
  - Tallest metric `t`: **mode 15** uses the picture run's font single-line height; **modes 14, 12, and 11** use the paragraph mark's font single-line height.
- `keepNext` before or on the picture paragraph keeps the picture line with its neighbor. An oversized picture taller than the body area is placed alone on a fresh page, overflowing below `body_bottom`, with the next paragraph on the following page.

---

## Part 7: Columns (carried over from earlier notes)

- **Column edges:** Rule 18 of [plain text](word-text.md) (`dots(snap(margin) + Σ snap(width + space))`, confirmed across 156 `phase3-pages/col.json` cases).
- **Unbalanced column flow:** Confirmed in mode 15 without keep/widow intervention (`wordtext.paginate` per column, dropping `before` at top of every column after column 1; 30/30 blind seed 9001).
- **Separator line (`w:cols/@w:sep`):** 0.75 pt wide, centred in the gap between columns, each edge rounded to a 600 dpi dot by itself (six or seven dots wide), top and content bottom snapped to dots; drawn only up to the last column with text. All 16 drawn rules in the lab's `column-rule` prints (modes 11 and 15, gaps of 120 and 721 twips) fit, and the 16 single-column-used controls draw none. The same rule is used between footnote columns, unchecked there.
- **Balanced columns before a continuous break:** Kept for a stronger model; exact 1-twip jump measurements are in `quire-corpus/sweep/own-pages/JUMP.md`.

---

## Open solid page borders

For a one-colour solid page frame, an omitted side contributes no stroke or spacing. With `offsetFrom="page"`, the perpendicular borders reach the paper edge; with `offsetFrom="text"`, they reach the corresponding text margin. Where two equal-width sides are present, Word still draws the corner piece twice. In the `page-sides` lab batch (32 cases, Letter/A4, modes 11 and 15), the bottom-only Letter frame at 19 pt from the paper edge and `sz=5` prints at x=0–5100, y=6437–6442 dots. The right endpoint can lie slightly past the PDF page edge after printer scaling. Partial shadowed frames were outside the measurements.

## Refused features and real-document counts

Every feature `predict.py` refuses (exit code 2) rather than guessing, with the share of real documents affected (`quire-corpus/web`: 612 parsed DOCX; `quire-corpus/lo`: 1,667 parsed DOCX):

| Refused / unconfirmed feature | Web DOCX (n=612) | LO DOCX (n=1,667) | Owner / status |
| --- | ---: | ---: | --- |
| Drawing / image inside header or footer | 164 (26.8%) | 93 (5.6%) | `own-images` |
| Far custom paper size (form selection unknown) | 40 (6.5%) | 244 (14.6%) | Unknown (PDF scale only) |
| Multi-column sections (`cols/@num > 1`) | 23 (3.8%) | 62 (3.7%) | Balancing kept in `JUMP.md` |
| Body table on active `docGrid` | 23 (3.8%) | 1 (0.1%) | Unconfirmed interaction |
| Body table + footnotes/endnotes in same section | 20 (3.3%) | 4 (0.2%) | Unconfirmed interaction |
| `docGrid` with non-zero `charSpace` (char grid) | 17 (2.8%) | 183 (11.0%) | Unmeasured |
| Partial / cell-level table borders (`tcBorders`) | 16 (2.6%) | 16 (1.0%) | `own-row-splits` / unmeasured |
| Page borders (`sectPr/pgBorders`) | 15 (2.5%) | 21 (1.3%) | Out of current scope |
| Inline picture on active `docGrid` | 11 (1.8%) | 5 (0.3%) | Unconfirmed interaction |
| Line numbering (`sectPr/lnNumType`) | 3 (0.5%) | 12 (0.7%) | Out of current scope |
| `docGrid` `linesAndChars` non-left horizontal snap | 3 (0.5%) | 2 (0.1%) | Unconfirmed (horizontal grid) |
| `sectPr/type="nextColumn"` break | 2 (0.3%) | 6 (0.4%) | Multi-column |
| Non-`top` `vAlign` with tables or pictures | 1 (0.2%) | 1 (0.1%) | Unconfirmed interaction |
| `pos="beneathText"` footnotes | 0 (0.0%) | 1 (0.1%) | Refused / unconfirmed |
| Non-`top` `vAlign` with footnotes or endnotes | 0 (0.0%) | 0 (0.0%) | Refused / unconfirmed |
| Endnote `numRestart="eachPage"` (Word prints `8`) | 0 (0.0%) | 0 (0.0%) | Unknown Word anomaly |

*(Plain-text/table/image refusals outside `pages` scope — splitting table rows, merged/autofit/floating tables, anchored drawings, kerning/tabs/unsupported fonts — belong to `own-row-splits`, `own-images`, and `word-text.md`.)*
