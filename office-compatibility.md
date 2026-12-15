# Quire — Perfect Microsoft Word Compatibility Roadmap

## North Star Goal

**Perfect Microsoft Word `.docx` compatibility** — to the point where an enterprise can use Quire daily on real contracts, reports, and client deliverables without ever breaking a file, and where Quire demonstrably achieves the **highest DOCX fidelity of any non-Word editor in existence**.

---

## The Two Halves of Compatibility

| Pillar | What It Means | Target |
|---|---|---|
| **1. Structural & Round-Trip Safety** | Opening any real-world `.docx`, editing it, and saving it back **never** triggers Word's *"We found a problem with some content"* repair dialog and **never** silently drops or mangles untouched styles, comments, SmartArt, content controls, fields, tracked changes, macros, or custom XML. | **99.99%+** (zero corruption, byte-for-byte preservation of untouched XML/parts, 0.000% self-round-trip pixel diff) |
| **2. Visual & Pagination Parity** | Rendered output (on screen and in PDF export) matches Microsoft Word's page count, line breaks, line heights, tables, floating layouts, borders, headers/footers, math, shapes, and charts. | **Best non-Word engine in existence** (99%+ on real-world corporate/legal/academic documents; driving every remaining discrepancy down via spec + ground-truth diffs) |

> **Why Quire can beat LibreOffice and OnlyOffice:**
> - LibreOffice translates every DOCX through an ODF-centric 1990s model (`SwDoc`), losing fidelity on both open and save.
> - OnlyOffice translates DOCX through a binary `.bin` + JS-canvas pipeline without surgical XML preservation.
> - Quire is **OOXML-native from day one** (twips, half-points, EMUs, `sectPr`, `abstractNum`, `tblStyle`), preserves untouched ZIP parts natively, and uses automated large-scale corpus auditing + spec-driven tests to close every gap systematically.

---

## Authoritative Specifications & References

Far more official specification exists than just ECMA-376 (~10,000+ pages of public Microsoft docs + machine-readable schemas):

1. **ECMA-376 / ISO/IEC 29500 (Parts 1–4, ~5,000 pages + official XSD schemas)**
   - Complete OOXML file format, element ordering, style cascade, numbering/override model, OMML math syntax, and all `<w:compat>` flags.
   - Includes machine-readable **`presetShapeDefinitions.xml`** (exact parametric formulas for all **187 DrawingML preset shapes**) and **`presetTextWarpDefinitions.xml`** (all **40 WordArt warps**).
2. **`[MS-OI29500]` — Office Implementation Information for ISO/IEC 29500 (~3,500 pages, public on Microsoft Learn)**
   - Microsoft's clause-by-clause companion specifying *exact Microsoft Word behavior*: default values, clamping limits, tie-breakers, `compatibilityMode` (11/12/14/15) differences, and every place Word diverges from or narrows ECMA-376.
3. **`[MS-DOCX]` — Word Extensions to OOXML (public on Microsoft Learn)**
   - All post-2007 Word namespaces (`w14:`, `w15:`, `w16:`, `w16cid:`, `w16cex:`, `w16sdtdh:`, `w16se:`): modern threaded comments, text effects (glow/reflection/3D/outline), collapsed headings, `paraId`, content control extensions.
4. **`[MS-ODRAWXML]` & `[MS-OE376]` (public on Microsoft Learn)**
   - DrawingML extensions (embedded SVG `asvg:svgBlip`, 3D shapes, curved text, modern chart extensions `cx:`).
5. **Unicode Technical Note #28 (UTN #28) & Murray Sargent's OMML Notes**
   - Authoritative layout rules from the author of Microsoft Word's math engine.
6. **`dotnet/Open-XML-SDK` (MIT-licensed, GitHub)**
   - Machine-readable OOXML schema definitions and semantic validation rules (exact element child order, Office-version rules, required attributes) used to guarantee Word never rejects a saved file.
7. **Local Research Notes**
   - [docs/research/onlyoffice-docx-study.md](docs/research/onlyoffice-docx-study.md)
   - [docs/research/oss-word-processors-2026.md](docs/research/oss-word-processors-2026.md)

---

## Real-World `.docx` Test Corpora & Bandwidth Guide

Never clone giant monorepos in full — use **shallow git sparse-checkout** (`--filter=blob:none --no-checkout --depth=1 --sparse`) so even a 1–10 Mbps connection only downloads the `.docx` files themselves.

### Tier 1 — Lightweight / Instant (~1–5 MB total, downloads in seconds)
Great for fast local iteration right away:
- **`python-docx` test fixtures** (`python-openxml/python-docx`, `tests/test_files/`) — ~1–2 MB, ~100 clean & real-world `.docx` files.
- **`mammoth.js` test fixtures** (`mwilliamson/mammoth.js`, `test/test-data/`) — ~1 MB, focused edge cases (lists, footnotes, tables, comments, shapes, images).
- **`pandoc` DOCX reader fixtures** (`jgm/pandoc`, `test/docx/`) — ~2 MB, ~80 tricky Word-authored files (tables, track changes, equations, headers, footnotes, citations, styles).
- **`docx-rs` / `docx4j` sample docs** — ~2–5 MB, real Word samples.

### Tier 2 — Large Torture Corpora (~40–150 MB via sparse-checkout; ideal for overnight or fast-internet USB transfer)
- **LibreOffice OOXML Regression Suite** (`LibreOffice/core`, sparse-checkout of `sw/qa/extras/ooxmlimport/data` and `sw/qa/extras/ooxmlexport*/data`):
  - **2,000+ real Microsoft Word-authored `.docx` torture files** collected over 15+ years of real corporate & user bug reports!
  - Many test files have corresponding C++ assertions (`sw/qa/extras/ooxmlimport/*.cxx`) documenting exact expected page counts, line counts, table widths, and XML properties.
  - Full repo is ~4 GB — **sparse-checkout of just `sw/qa/extras/ooxml*` is ~80–150 MB**:
    ```sh
    git clone --filter=blob:none --no-checkout --depth=1 --sparse \
      https://github.com/LibreOffice/core.git /tmp/lo-ooxml
    cd /tmp/lo-ooxml
    git sparse-checkout set \
      sw/qa/extras/ooxmlimport/data \
      sw/qa/extras/ooxmlexport/data \
      sw/qa/extras/ooxmlexport2/data \
      sw/qa/extras/ooxmlexport3/data \
      sw/qa/extras/ooxmlexport4/data \
      sw/qa/extras/ooxmlexport5/data
    git checkout
    ```
- **Apache POI test corpus** (`apache/poi`, sparse-checkout of `test-data/document`): ~300+ real-world `.docx` and `.doc` files (~25–40 MB).
- **Open-XML-SDK test assets** (`dotnet/Open-XML-SDK`, sparse-checkout of `test/DocumentFormat.OpenXml.Tests.Assets/assets/TestFiles`): ~15–25 MB.

### Tier 3 — Real Microsoft Word Ground-Truth PDFs (Without Owning Windows)
To verify exact visual & pagination layout against real Microsoft Word without a Windows VM:
1. **Paired public `.docx` + Word-exported `.pdf` files:** Government/court forms, academic templates, and LibreOffice Bugzilla OOXML attachments that include both the original `.docx` and Microsoft Word's PDF export.
2. **Microsoft Word for the Web (free OneDrive):** Upload a folder of our isolated micro-fixtures once → Download as PDF. Runs Microsoft's actual server-side Word layout engine; commit the extracted layout metrics (or reference PDFs) as permanent regression tests.
3. **`tools/word-render.ps1`:** Automated COM batch renderer whenever any Windows machine with Word is available.

---

## Automated AI-Driven Compatibility Loop

```
  Real-world .docx corpus (hundreds → thousands of files)
             │
             ▼
    `quire-cli audit <dir>`
      1. Parse & open (zero panics, zero errors)
      2. Telemetry: rank every unhandled XML tag, attribute, namespace, & ZIP part by frequency
      3. Layout & PDF export (zero panics, measure open/layout speed)
      4. Save → Validate OOXML package & ECMA-376 child element order
      5. Re-open & verify structural/text/pixel round-trip stability
             │
             ▼
    Pick top-frequency gaps / failures → Consult ECMA-376 + [MS-OI29500] + [MS-DOCX]
             │
             ▼
    Implement fix + minimal focused unit/round-trip regression test → Re-run audit → Push
```

---

## Phased Execution Plan

### Phase 1 — Measurement, Telemetry & OOXML Validator
- [x] **`quire-cli audit <dir>` & `quire-cli validate <file>`**: Batch-audit directories of `.docx` files for:
  - Open / layout / save / reopen pass rate (zero panics, zero errors).
  - **Unhandled OOXML telemetry:** exact ranked counts of every ignored/unknown XML element, namespace, and package part across real-world documents.
  - **Built-in OOXML validator (`quire_formats::docx::validate`):** verifies `[Content_Types].xml`, root & part `.rels` target resolution, well-formed XML, unique IDs (`docPr/@id`, `rId`), `w:tc` trailing `w:p`, `w:body` trailing `w:sectPr`, and strict ECMA-376 child-element ordering for `w:pPr`, `w:rPr`, `w:tblPr`, `w:trPr`, `w:tcPr`, `w:sectPr`, `w:settings`, `w:styles`, `w:numbering`, `w:lvl`.
  - **Round-trip invariants:** text preservation and paragraph/table structure preservation.
- [x] **Pull Tier 1 + Tier 2 real-world corpora into persistent `~/dev/external/quire-corpus/`** (192 MB total, **1,868 `.docx` files**: `libreoffice` 1,543, `pandoc` 136, `poi` 130, `open-xml-sdk` 38, `mammoth` 17, `python-docx` 4) via shallow git sparse-checkout.
- [x] Fix every crash, stack overflow, validation failure, and round-trip drift exposed across all **1,868 files** (XML nesting depth guard + iterative `El::drop`, `numbering.xml` `w:numPicBullet`/`w:numIdMacAtCleanup` order, `w14:*` order, `w:footnoteColumns` order, `patch_settings` `displayBackgroundShape`/`gutterAtTop`/explicit-false handling, preserved DrawingML/textbox `REL_HYPERLINK` `r:id`s, `comments.xml.rels` + media emission, `<w:del>` `<w:tab/>`/`<w:br/>` preservation, whole-word drop cap preservation, `mc:AlternateContent` Choice selection, `w:lvl/w:pStyle` + `w:styleLink`/`w:numStyleLink`).

### Phase 2 — Bulletproof Round-Trip & Surgical Preservation ("Never Break a Client File")
- [ ] **Surgical XML preservation for untouched nodes:** preserve raw XML for unmodified paragraphs, tables, and runs in valid ECMA-376 schema position. *(Block/row/cell/inline `w:customXml`, inline `w:smartTag`, and `w:permStart`/`w:permEnd` are now preserved losslessly.)*
- [x] **Content Controls (`w:sdt` / `w:sdtContent`):** unwrap & display editable content while preserving block, row, cell, and inline `<w:sdt><w:sdtPr>…</w:sdtPr><w:sdtEndPr>…</w:sdtEndPr><w:sdtContent>` wrapper metadata cleanly across edits, splits, and round-trip (201 corpus files, 641 SDTs verified).
- [x] **`mc:AlternateContent` (`mc:Choice` / `mc:Fallback`):** evaluate supported `Requires` namespaces cleanly (`wps`, `wpg`, `wpc`, `w14`, `wp14`, `a14`, etc.) preferring DrawingML over VML fallback, with automatic fallback to `mc:Fallback` and full XML round-trip preservation.
- [x] **SmartArt (`dgm:*`) visual rendering + preservation:** render Word's pre-computed DrawingML fallback (`word/diagrams/drawing*.xml`, linked via `r:dm`/`dsp:drawing`) while preserving all `diagrams/*` parts verbatim. *(Still expand fallback when `drawing*.xml` is absent, e.g. `pandoc/diagram.docx`.)*
- [x] **OLE / Embedded Objects (`w:object` / `o:OLEObject`):** render cached preview images (`v:imagedata` EMF/WMF/PNG with `w:dxaOrig`/`w:dyaOrig` dimension fallback) while preserving `o:OLEObject` and `embeddings/*` parts verbatim across round-trip.
- [x] **Modern Comments (`w15:commentsEx`, `w16cid:commentsIds`, `w16cex:commentsExtensible`):** full read + synchronized write of `w15:commentsEx` (`paraIdParent`, `done`), `w16cid:commentsIds` (`durableId`), `w16cex:commentsExtensible` (`dateUtc`), and `comments.xml.rels`.
- [x] **Strict OOXML (`purl.oclc.org/ooxml/...`) namespace support:** seamlessly normalize ISO 29500 Strict namespaces & relationship types alongside Transitional `.docx`.

### Phase 3 — High-Impact Word Layout & Object Parity
- [x] **Floating tables (`w:tblpPr`):** positioned tables with text wrap around them, relative to page/margin/column/paragraph.
- [x] **Full Table Style Conditional Formatting (`w:cnfStyle` + `w:tblStylePr`):** exact ECMA-376 / `[MS-OI29500]` precedence matrix (wholeTable → banding with `tblStyleRowBandSize`/`ColBandSize` → first/last row/col → corner cells → direct overrides), `w:cnfStyle` row/cell bitmasks, `w:tblLook` bitmask + named attribute overrides, inside borders, and `w:gridBefore`/`w:gridAfter`.
- [x] **Word `tblLayout="autofit"` column-width solver:** reconciles `w:tblGrid`, cell `w:tcW` (`dxa` / `pct` / `auto`), `w:tblW` (`dxa` / `pct` / `auto`), minimum unbroken word width, and preferred content width.
- [x] **Section-level Footnote/Endnote Properties & Numbering Restarts (`w:sectPr/w:footnotePr`, `w:endnotePr`, `w:numRestart`):** `continuous`, `eachSect`, and `eachPage` restarts plus per-section `numFmt`/`numStart`/`pos` overrides, and `w:pPr/w:suppressLineNumbers` (340 corpus files).
- [x] **All 187 DrawingML Preset Shapes:** code-generated exact parametric bytecode evaluator directly from ECMA-376 `presetShapeDefinitions.xml` (`tools/gen-presets.py` → `crates/quire-layout/src/presets.rs`) supporting all 17 guide formula ops, named `a:avLst` overrides, `arcTo`/`quadBezTo`/`cubicBezTo`, and 3D `FillMod` path shading (`lighten`/`lightenLess`/`darken`/`darkenLess`) at zero startup cost.
- [x] **Float wrap polygons (`wp:wrapTight` / `wp:wrapThrough` + `wp:wrapPolygon`), `allowOverlap`, and `layoutInCell`:** contour line-wrapping around non-rectangular images and shapes, `allowOverlap="0"` vertical float collision avoidance, and `layoutInCell` cell-box positioning + in-cell text wrapping.
- [x] **Field Engine (`w:fldSimple` + complex `begin`/`separate`/`end` fields):** preserve & evaluate `PAGE`, `NUMPAGES`, `SECTION`, `SECTIONPAGES`, `STYLEREF` (with `\l`), `PAGEREF` (with `\p`), `REF`, `SEQ` (`\r`/`\c`/`\h`), `TITLE`/`AUTHOR`/`SUBJECT`/`KEYWORDS`/`COMMENTS`/`DOCPROPERTY`, `NUMWORDS`/`NUMCHARS`, `IF` (numeric + glob), `= <formula>` (`SUM`/`AVERAGE`/`MIN`/`MAX`/`COUNT`/`ROUND`/`IF`/`AND`/`OR`/`NOT` + `\#` picture), `DATE`/`TIME`/`CREATEDATE`/`SAVEDATE` (`\@` picture), `FILENAME`, plus `\*` format switches (`ROMAN`, `ALPHABETIC`, `Ordinal`, `CardText`, `OrdText`, `Upper`/`Lower`/`Caps`/`FirstCap`). *(Zero overhead on field-free docs; preserves cached Word results when present.)*
- [x] **VML legacy shapes & textboxes (`w:pict` / `v:shape` / `v:rect` / `v:roundrect` / `v:oval` / `v:line` / `v:group` / `v:textbox`):** full rendering of older Word/fallback shapes, callouts, lines (dashes + arrows), groups, watermarks, and `w:txbxContent` textboxes with lossless `source_xml` round-trip preservation.
- [x] **Chart fidelity (`c:*` + `cx:*`):** combo charts, secondary axes, data tables (`c:dTable`), smooth Catmull-Rom cubic Bezier lines (`c:smooth` / `scatterStyle="smooth"`), radar/bubble/doughnut/stock, Office 2016+ `cx:chartSpace` waterfall charts, explicit `c:min`/`c:max`/`c:majorUnit` bounds, and Excel-style auto-axis nice tick selection.

### Phase 4 — Font, Typography & Micro-Metric Precision
- [x] **Embedded DOCX Fonts (`word/fonts/*.odttf`):** parse `fontTable.xml` `w:embedRegular`/`w:embedBold`/`w:embedItalic`/`w:embedBoldItalic` + `w:fontKey` GUID XOR de-obfuscation and load directly into `FontSystem` & Rune UI.
- [x] **Full Office Metric-Equivalent Font Matrix:** map metric-compatible open fonts for Calibri (Carlito, bundled), Cambria (Caladea, bundled), Arial (Liberation Sans), Times New Roman (Liberation Serif), Courier New (Liberation Mono), Segoe UI (Selawik), Georgia (Gelasio), Aptos family, Candara/Corbel/Constantia, Symbol (OpenSymbol), and Wingdings/Webdings.
- [x] **Exact Word Line-Height Math (`[MS-OI29500]`):** OS/2 `USE_TYPO_METRICS` (`sTypoAscender` + `-sTypoDescender` + `sTypoLineGap`) vs `usWinAscent`/`usWinDescent` + `hhea` leading.
- [x] **Word Justification Space Compression:** Word 2013+ (`compatibilityMode >= 15`) compresses inter-word spaces by up to 20% to pull a slightly overflowing word onto a justified line instead of wrapping early, while legacy `compatibilityMode <= 14` preserves non-compressing wrap behavior.
- [x] **Core `<w:compat>` & `compatibilityMode` Matrix:** `[MS-OI29500]` layout flags implemented and tested: `contextualSpacing`, `suppressTopSpacing`, `suppressSpBfAfterPgBrk`, `doNotExpandShiftReturn`, `doNotUseHTMLParagraphAutoSpacing`, `splitPgBreakAndParaMark`, `dontBreakWrappedTables`, `ulTrailSpace`, `useSingleBorderforContiguousCells`, `footnoteLayoutLikeWW8`, and `compatibilityMode`.
- [x] **Automatic & Manual Hyphenation:** `w:autoHyphenation` via Liang patterns (`hypher`, per-run `w:lang`), Word's `w:hyphenationZone` (default 360 twips; explicit 0 honoured), `w:consecutiveHyphenLimit`, `w:doNotHyphenateCaps`, paragraph `w:suppressAutoHyphens`, and `w:softHyphen` breaks drawing a visible hyphen only at line ends (hyphen width counted against the margin and justification).
- [x] **Table row/cell layout details:** `w:tcPr/w:hideMark` (empty cells add no row height), `w:trPr/w:jc` row alignment, `pageBreakBefore` on a table's first cell paragraph starts the table on a new page, and header rows too tall to leave room for a body row are not repeated.
- [x] **Character borders (`w:rPr/w:bdr`):** boxed runs (adjacent runs with the same border share one box) drawn on canvas and in PDF, lossless round-trip. *(Open: Word reserves border width + `w:space` horizontally.)*
- [x] **Break & spacing semantics (verified against LibreOffice's Word-derived page-count assertions):** a page break ending a section's last paragraph doesn't stack with a next-page section break; empty section-break paragraphs right after a table or at the top of a page a page break started take no space; space after before a page/section break consolidates with the next page's first space before (`before - after`, 0 under contextual spacing); the last `w:default` style wins; empty list labels (`w:lvlText w:val=""`) add no tab or height; Word 2013+ tabs starting at the right margin wrap, while tab stops past the margin are honoured only under `w:tabOverMargin` / `compatibilityMode < 15`.
- [x] **Legacy text frames (`w:framePr` without `w:dropCap`, 51 corpus files):** consecutive paragraphs with the same frame are laid out at the frame width and positioned by `hAnchor`/`vAnchor` (page/margin/text), `x`/`y` or `xAlign`/`yAlign`, sized by `w`/`h`/`hRule`; body text wraps around (`around`/`auto`), below (`notBeside`) or under (`none`) with `hSpace`/`vSpace`. Kept verbatim for round-trip.
- [x] **More Word spacing rules:** `w:doNotUseHTMLParagraphAutoSpacing` makes space after + space before cumulative; spaces/tabs and floating objects don't size lines with other content; lines pushed below floats drop that gap on a new page; negative (exact) page margins.
- [x] **Positional Tabs (`w:ptab`):** left/center/right alignment relative to the margins or indents (ignoring tab stops) with leaders, kept verbatim for round-trip (previously flattened to `w:tab`); exported as tabs to ODT/HTML/Markdown.
- [x] **PDF text extraction with ligatures:** ligature glyphs (Carlito `ft`/`fi`/`ffi`/`fl`) now carry all their characters, so copy/search in exported PDFs no longer drops letters ("after" → "afer").
- [x] **Document Line Grid (`w:docGrid w:type="lines"|"linesAndChars"|"snapToChars"` + `w:linePitch`):** body lines snap to whole multiples of the pitch with text centred (Word/LibreOffice MS grid metrics), proportional spacing scales the pitch, exact replaces it, at-least floors it (at-least 0 disables grid extra), inline objects stay top-aligned, `w:snapToGrid="0"` paragraphs and table cells/headers/notes keep natural heights. Closer to LibreOffice on 33/38 corpus grid files. *(Open: ~2pt in-cell baseline offset vs LibreOffice pending a Word reference; `w:adjustLineHeightInTable`; character grid pitch.)*
- [x] **Continuous Multi-Column Section Balancing:** balanced column height convergence before continuous section breaks (`flow.rs:place_balanced`) + multi-page footnote continuation.

### Phase 5 — Real-Word Ground-Truth Proof & Benchmarks
- [x] **Structural PDF Diff in `quire-cli compat`:** compare both raster pixels and extracted PDF text bounding boxes (`pdftotext -bbox-layout`) — reporting exact page count match, per-line break parity %, median/max baseline Y drift (pt), and horizontal line-width drift (pt).
- [ ] **100+ Isolated Word Micro-Fixtures:** one Word rule per fixture, covering every subtle `[MS-OI29500]` behavior (27/100+ fixtures built and verified at 0.000% RT pixel diff).
- [x] **Tier 2 Corpus Gate (LibreOffice 1,543 OOXML files + Apache POI + Open-XML-SDK + Pandoc + Mammoth + python-docx = 1,868 files):** **100.0% pass rate** (zero panics, zero PDF failures, zero new schema errors, zero text or page-count RT drift across all 1,847 valid/unencrypted `.docx` files).
- [ ] **Published Compatibility Scorecard:** side-by-side results on paired real-Word `.docx`/`.pdf` benchmarks comparing Quire against LibreOffice and OnlyOffice.

---

## Baseline Log

### 2026-12-14 — Phase 1 Initial Baseline (Tier 1 Corpus: 157 files, 14.3 MB total)
- **Sources:** `mammoth.js` (1.1 MB) + `python-docx` (4.2 MB) + `pandoc` (9.0 MB) via shallow git sparse-checkout.
- **Before fixes:** `157/157` open/layout/save/reopen/RT-text OK; `151/157` strict valid (5 newly introduced ECMA-376 `word/numbering.xml` ordering errors where `<w:numIdMacAtCleanup>` preceded `<w:abstractNum>`).
- **After Phase 1 fixes:**
  - Open / Layout / Save / Re-open / RT text+structure: **157/157 (100.0%)** in **0.38s**.
  - Zero NEW OOXML validation errors: **157/157 (100.0%)** (`156/157` strict clean; Quire auto-repaired 2 broken source files; remaining 1 is `utf8-bom.docx` whose source `styles.xml`/`settings.xml` already had 11 pre-existing order errors).
  - WML element coverage: **81,952 / 83,304 (98.4%)**.
  - **Next highest-frequency actionable gaps from corpus:** section-level `<w:sectPr><w:footnotePr>` / `<w:numRestart>` (41 files), `m:mathPr` document math settings (19 files), `w:sdt`/`w:sdtPr` round-trip metadata preservation (5 files), SmartArt without `drawing*.xml`, and Tier 2 LibreOffice OOXML regression suite (~2,000+ files).

### 2026-12-15 — LibreOffice cross-check of the `ooxmlexport` suite (1,372 files)
- `quire-cli compat <dir> --lo` over all 1,372 LibreOffice `ooxmlexport` test documents: 74 page-count mismatches vs LibreOffice. LibreOffice's own C++ tests assert the Word page count for 37 of them; **27 of those 37 now match** (overall mismatches vs LibreOffice: 74 → 53, several of the remainder being cases where Quire now matches the asserted Word count and LibreOffice doesn't) (`defaultStyle`, `fdo74605`, `rhbz988516`, `section_break_after_table`, `tdf83309`, `tdf88496` 23→3 pages, `tdf89377`, `tdf142404_*`, `tdf165047_*`, `tdf170119`, ...).
- **Remaining asserted mismatches (Quire/expected pages):** `tdf115719` 1/2 + `tdf115719b` 1/2 (paragraph-relative wrapping floats running off the page: moving the anchor paragraph fixes these but breaks the near-identical `tdf123243`, so the real Word rule is still unknown), `tdf126287` 3/2 (now 0.85pt short of fitting: twip rounding of exact spacing?), `tdf143384_tableInFoot_negativeMargins` 2/1 (last empty paragraph spills by 12pt), `tdf149649` 1/2, `tdf154481` 8/7, `tdf38575_fullWidthLine` 2/4. Use `quire-cli dump FILE` (`QUIRE_DUMP_LINES=1`, `QUIRE_DUMP_HF=1`) to see per-page placement.
- `ooxmlimport` suite (162 files): 7 page-count mismatches vs LibreOffice; fixed the one asserted (`tdf108714`: body-level `w:br` belongs to the next paragraph / table).
- Also: text with no `w:sz` anywhere is 10pt (was 11pt); `w:defaultTabStop` 16-bit overflow; PDF text extraction lost ligature characters (Carlito `ft`/`fi`), and `w:cols w:space` was dropped on unequal columns (round-trip drift).

### 2026-12-14 — Tier 2 Full Torture Corpus Gate (1,868 files, 192 MB in `~/dev/external/quire-corpus/`)
- **Sources:** `LibreOffice/core` OOXML suite (1,543 `.docx`, 107 MB) + `jgm/pandoc` (136 `.docx`, 9.0 MB) + `apache/poi` (130 `.docx`, 54 MB) + `dotnet/Open-XML-SDK` (38 `.docx`, 17 MB) + `mammoth.js` (17 `.docx`, 1.1 MB) + `python-docx` (4 `.docx`, 4.2 MB).
- **Initial run findings:** 1 stack overflow (`poi/deep-table-cell.docx` — 5,000 nested tables), 16 files with NEW OOXML errors (14 dropped `REL_HYPERLINK` refs in preserved DrawingML/textboxes, 1 missing `comments.xml.rels`, 1 `displayBackgroundShape` order error in `settings.xml`), and 5 RT text/structure drifts (4 `<w:del>` tab-to-space conversions, 1 whole-word drop cap split).
- **After fixes + Phase 2/3 upgrades (block `w:sdt` preservation, table `w:cnfStyle`/`w:tblLook`/autofit/`w:gridBefore`, `w:suppressLineNumbers`, section `w:footnotePr`/`w:endnotePr` & `w:numRestart` `eachSect`/`eachPage`, expanded Office font map):**
  - Open OK: **1,847 / 1,868 (98.9%)** *(all 21 errors are legitimately unopenable: 6 password-encrypted files, 13 ClusterFuzz truncated/corrupt ZIPs, 1 malformed XML, 1 5,000-deep XML bomb — **100.0%** of valid `.docx` files open cleanly)*.
  - Layout OK: **1,847 / 1,847 (100.0%)**.
  - PDF export OK (`--pdf`): **1,847 / 1,847 (100.0%)**.
  - Save / Re-open OK: **1,847 / 1,847 (100.0%)**.
  - RT text + structure exact: **1,847 / 1,847 (100.0%)**.
  - RT page-count exact: **1,847 / 1,847 (100.0%)**.
  - Zero NEW OOXML validation errors: **1,847 / 1,847 (100.0%)** *(1,752/1,847 strict clean vs 1,720/1,868 source clean — Quire auto-repaired 32+ broken source files)*.
  - Full 1,868-file `--pdf` audit runtime: **14.67s**; WML element coverage: **2,105,989 / 2,183,581 (96.4%)**.
  - **Performance benchmark (`quire-cli bench` + headless Rune snapshot):**
    - `small-1p` (1p): Open **0.19 ms**, First 6p **1.87 ms**, Relayout **0.00 ms** *(vs `nvim --headless`: 9.89 ms)*.
    - `medium-30p` (30p): Open **0.59 ms**, First 6p **3.14 ms**, Full **13.02 ms**, Relayout **0.13 ms**.
    - `huge-200p` (208p): Open **3.97 ms**, First 6p **3.49 ms**, Full **108.86 ms**, Relayout **1.21 ms**; headless Rune first frame **35.0 ms** (identical to 1-page doc!).
    - `media-heavy` (7.3 MB, 20 images): Open **1.66 ms**, First 6p **2.44 ms**, Relayout **0.06 ms**, MediaLoad **0/20** (zero blocking image decode).
    - Cold GUI startup overlaps `Engine::new()` (fontconfig) in parallel with file I/O + DOCX parse; `doc.changes()` does zero allocations on clean docs; `set_zoom` skips full relayout in paged mode.
  - **Completed in `v0.2.0`:** All 187 ECMA-376 preset shapes (`presets.rs` + `FillMod` 3D shading + named `avLst`), Word field evaluation engine (`fields.rs`), Word 2013+ justification space compression, OS/2 `USE_TYPO_METRICS` + `sTypoLineGap`, `doNotUseHTMLParagraphAutoSpacing` / `splitPgBreakAndParaMark` / `dontBreakWrappedTables`, and startup/relayout perf optimizations.
  - **Completed in `v0.3.0`:** Float `allowOverlap="0"` collision avoidance + `layoutInCell` cell-box positioning & in-cell text wrapping; wired `w:splitPgBreakAndParaMark` and `w:dontBreakWrappedTables` (with multi-page floating table splitting when false); full legacy VML shapes/lines/groups/`v:textbox` rendering & lossless round-trip (`w:pict` + `mc:Fallback`); structural PDF text/bbox diff (`pdftotext -bbox-layout`) in `quire-cli compat`; expanded `[MS-OI29500]` fixture suite to 20 fixtures (**20/20** at `0.000%` RT pixel diff; **111/111** workspace tests; **1,847/1,847 (100.0%)** corpus `--pdf` audit in **14.32s**; `small-1p` open **0.19 ms**, `huge-200p` first 6p **3.19 ms**).
  - **Completed post-`v0.3.0` (Phase 2/3/4 milestone):** Real-world layout fixes (inline image/shape proportional `LineSpacing::Multiple`, last-line-of-page `fit_height` under `Multiple`, wide fixed-layout/explicit-`dxa` tables with negative `tblInd`, built-in `Heading 1..9` outline fallback); inline/row/cell `w:sdt` + `w:customXml` + `w:smartTag` + `w:permStart`/`w:permEnd` wrapper preservation; synchronized `w16cid:commentsIds` & `w16cex:commentsExtensible` modern comments; OLE `w:object` `w:dxaOrig`/`w:dyaOrig` fallback; chart smooth Bezier curves (`c:smooth`), `c:dTable` data tables, explicit `c:min`/`c:max`/`c:majorUnit` axis scaling, and Office 2016+ `cx:chartSpace` waterfall charts; `<w:compat>` flags (`ulTrailSpace`, `suppressSpBfAfterPgBrk`, `useSingleBorderforContiguousCells`, `footnoteLayoutLikeWW8`); expanded compat suite to **25/25** fixtures at `0.000%` RT pixel diff (**116/116** workspace tests; **1,847/1,847 (100.0%)** corpus `--pdf` audit in **14.37s**).
  - **Next focus:** the remaining LibreOffice-asserted page-count mismatches above, surgical raw-XML preservation for untouched paragraphs/tables/runs, expanding micro-fixtures toward 100+, and building the side-by-side Microsoft Word reference PDF scorecard.
