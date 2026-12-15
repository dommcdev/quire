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
- [x] **Pull Tier 1 lightweight real-world corpus** (`mammoth` 1.1 MB + `python-docx` 4.2 MB + `pandoc` 9.0 MB = **14.3 MB**, **157 `.docx` files**) into `/tmp/quire-corpus/` and capture our first real-world baseline report.
- [x] Fix every crash, validation failure, and top unhandled tags exposed by Tier 1 (`numbering.xml` `w:numPicBullet`/`w:numIdMacAtCleanup` ECMA-376 order, `w14:*` order before `w:rPrChange`, `w:footnoteColumns` order in `sectPr`, `patch_settings` `after_gutter_top` & untouched explicit-false tags, `mc:AlternateContent` Choice-over-Fallback selection, `w:lvl/w:pStyle` + `w:abstractNum/w:styleLink`/`w:numStyleLink`).

### Phase 2 — Bulletproof Round-Trip & Surgical Preservation ("Never Break a Client File")
- [ ] **Surgical XML preservation for untouched nodes:** preserve raw XML for unmodified paragraphs, tables, runs, `w:sdt` content controls, `w:customXml`, `w:smartTag`, `w:permStart`/`w:permEnd`, and unknown child elements in valid ECMA-376 schema position.
- [ ] **Content Controls (`w:sdt` / `w:sdtContent`):** unwrap & display content (block-level, inline-level, table-row, and table-cell SDTs are read) while preserving `w:sdtPr` wrapper metadata on round-trip.
- [x] **`mc:AlternateContent` (`mc:Choice` / `mc:Fallback`):** evaluate supported `Requires` namespaces cleanly (`wps`, `wpg`, `wpc`, `w14`, `wp14`, `a14`, etc.) preferring DrawingML over VML fallback, with automatic fallback to `mc:Fallback` and full XML round-trip preservation.
- [x] **SmartArt (`dgm:*`) visual rendering + preservation:** render Word's pre-computed DrawingML fallback (`word/diagrams/drawing*.xml`, linked via `r:dm`/`dsp:drawing`) while preserving all `diagrams/*` parts verbatim. *(Still expand fallback when `drawing*.xml` is absent, e.g. `pandoc/diagram.docx`.)*
- [ ] **OLE / Embedded Objects (`w:object` / `o:OLEObject`):** render cached preview image (`v:imagedata` EMF/WMF/PNG — done) and expand VML textbox/object preservation across all embedded formats.
- [ ] **Modern Comments (`w15:commentsEx`, `w16cid:commentsIds`, `w16cex:commentsExtensible`):** `w15:commentsEx` (`paraIdParent`, `done`) is supported; preserve `w16cid` & `w16cex` metadata cleanly on round-trip.
- [x] **Strict OOXML (`purl.oclc.org/ooxml/...`) namespace support:** seamlessly normalize ISO 29500 Strict namespaces & relationship types alongside Transitional `.docx`.

### Phase 3 — High-Impact Word Layout & Object Parity
- [ ] **Floating tables (`w:tblpPr`):** positioned tables with text wrap around them, relative to page/margin/column/paragraph.
- [ ] **Full Table Style Conditional Formatting (`w:cnfStyle` + `w:tblStylePr`):** exact ECMA-376 / `[MS-OI29500]` precedence matrix (wholeTable → banding → first/last row/col → corner cells → direct overrides) and `tblLook` bitmask handling.
- [ ] **Word `tblLayout="autofit"` column-width solver:** match Word's exact reconciliation of `w:tblGrid`, cell `w:tcW` (`dxa` / `pct` / `auto`), `w:tblW`, minimum unbroken word width, and preferred content width.
- [ ] **All 187 DrawingML Preset Shapes:** code-generate exact parametric geometry evaluation directly from ECMA-376 `presetShapeDefinitions.xml` (replacing manual per-shape approximations).
- [ ] **Float wrap polygons (`wp:wrapTight` / `wp:wrapThrough` + `wp:wrapPolygon`):** contour line-wrapping around non-rectangular images and shapes, plus `allowOverlap` and `layoutInCell`.
- [ ] **Field Engine (`w:fldSimple` + complex `begin`/`separate`/`end` fields):** preserve & evaluate `TOC`, `REF`, `PAGEREF`, `STYLEREF`, `SEQ`, `DOCPROPERTY`, `AUTHOR`, `TITLE`, `FILENAME`, `DATE`/`TIME`/`CREATEDATE`/`SAVEDATE`, `IF`, `MERGEFIELD`, `HYPERLINK`, `NUMWORDS`, `SECTIONPAGES`, `EQ`.
- [ ] **VML legacy shapes & textboxes (`w:pict` / `v:shape` / `v:textbox`):** full rendering of older Word/fallback shapes, callouts, lines, and watermarks.
- [ ] **Chart fidelity (`c:*` + `cx:*`):** combo charts, secondary axes, data tables, smooth lines, radar/bubble/doughnut/waterfall, exact auto-axis tick selection matching Word/Excel.

### Phase 4 — Font, Typography & Micro-Metric Precision
- [ ] **Embedded DOCX Fonts (`word/fonts/*.odttf`):** parse `fontTable.xml` `w:embedRegular`/`w:embedBold`/`w:embedItalic`/`w:embedBoldItalic` + `w:fontKey` GUID XOR de-obfuscation and load directly into `FontSystem` so embedded-font docs render with 100% exact glyphs.
- [ ] **Full Office Metric-Equivalent Font Matrix:** map and/or bundle metric-compatible open fonts for Calibri (Carlito), Cambria (Caladea), Arial (Liberation Sans), Times New Roman (Liberation Serif), Courier New (Liberation Mono), Segoe UI (Selawik), Georgia (Gelasio), Aptos, Symbol, and Wingdings.
- [ ] **Exact Word Line-Height Math (`[MS-OI29500]`):** match Word's OS/2 `usWinAscent`/`usWinDescent` vs `sTypoAscender`/`sTypoDescender`/`sTypoLineGap` + `USE_TYPO_METRICS` + `w:spacing/@w:lineRule="auto"` across `compatibilityMode` 11/12/14/15.
- [ ] **Word Justification Space Compression:** match Word's inter-word space compression heuristic (shrinking spaces slightly before wrapping a word) so justified paragraphs match Word's exact line breaks.
- [ ] **Complete `<w:compat>` & `compatibilityMode` Matrix:** systematically implement `[MS-OI29500]` layout flags (`contextualSpacing`, `suppressSpacingAtTopOfPage`, `doNotExpandShiftReturn`, `useSingleBorderforContiguousCells`, `splitPgBreakAndParaMark`, `balanceSingleByteDoubleByteWidth`, `dontBreakWrappedTables`, `footnoteLayoutLikeWW8`, etc.).
- [ ] **Continuous Multi-Column Section Balancing & Footnote-Pagination Interactions:** exact column balancing before continuous breaks and widow/orphan + `keepNext` + footnote splitting convergence.

### Phase 5 — Real-Word Ground-Truth Proof & Benchmarks
- [ ] **Structural PDF Diff in `quire-cli compat`:** compare not only raster pixels, but also extracted PDF text bounding boxes — reporting exact page count match, per-line break match %, median/max baseline Y error (in pt), and column-width drift.
- [ ] **100+ Isolated Word Micro-Fixtures:** one Word rule per fixture, covering every subtle `[MS-OI29500]` behavior.
- [ ] **Tier 2 Corpus Gate (LibreOffice 2,000+ OOXML files + Apache POI):** 100% pass rate (zero panics, zero schema errors, zero text loss).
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
