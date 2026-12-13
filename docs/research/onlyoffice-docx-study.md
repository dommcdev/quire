# ONLYOFFICE word-processing fidelity study (core + sdkjs)

Snapshot studied: `ONLYOFFICE/core` @ ed63e94 and `ONLYOFFICE/sdkjs` @ 9d21388, both committed 2026-10-15.
The repos were shallow-cloned into a scratch directory, read only, and not built.
Paths below are relative to those clones.

> **Licensing note:** ONLYOFFICE core and sdkjs are AGPL-3.0. A line-by-line port of their code into
> our Rust project would make our code a derivative work. Treat this report as a record of their
> *behaviour*: the rules, constants and Word quirks they discovered. Re-implement that behaviour cleanly
> and check it against real Word output.

---------------------------------------------------------------------------------------------------

## 0. TL;DR

1. **Pipeline.** All Word formats go through one funnel: `doc → docx`, `odt → docx`, `docx → DOCY`. DOCY
   (also called "Editor.bin" or "doct") is a typed TLV binary format that sdkjs deserializes
   (`Serialize2.js`). Saving runs the same chain backwards: `DOCY → docx`, then `docx → odt`. There is
   **no DOC export**. Every hop is a typed re-serialization, so anything that is not modelled at every
   hop is **lost**. Examples: `w:customXml` (including its content), unknown elements, most `extLst`,
   the non-chosen `mc:AlternateContent` branch, the underline style (it becomes a bool), `w:w`, `w:kern`,
   `w:eastAsianLayout`, unknown simple fields, and most compat flags.
2. **Property resolution** (sdkjs `Styles.js`, `Paragraph.js`, `Run.js`), in order:
   docDefaults → (table style: whole table + conditional formats, if in a cell) → paragraph style chain
   (basedOn, root first; Normal if there is no pStyle; style-linked numbering lvl pPr) → numbering lvl pPr
   (from a direct numPr) → direct pPr.
   Runs: compiled paragraph TextPr → rStyle chain → direct rPr → theme-font and theme-colour resolution.
   Merging is a plain "defined value overrides". **Toggle properties (b/i/caps/...) are not XORed**,
   which deviates from the spec.
3. **"Single" line height in Word mode:**
   - ascent = `OS/2.usWinAscent` and descent = `OS/2.usWinDescent`, or the typo metrics when
     `fsSelection` bit 7 (USE_TYPO_METRICS) is set.
   - height = max(FreeType `face->height` (hhea asc − desc + lineGap), asc + desc + gap).
   - The extra (height − asc − desc) is **added above** the baseline.
   - Fonts with CJK codepage bits get ×1.3.
   - auto lines multiply the whole text height; exact lines shrink descent first, then ascent; atLeast
     lines put the extra above the text.
4. **Paragraph spacing:**
   - Before/after collapse to `max(prevAfter, curBefore)`.
   - contextualSpacing zeroes spacing between paragraphs with the same style.
   - Before is suppressed at the top of a page, except on the first page of a section and in tables.
   - After may overflow the bottom margin.
   - widow/orphan and keepNext/keepLines are done by optimistic layout followed by a forced re-layout
     of the page.
5. **Fonts.** Missing fonts are matched with Windows-mapper-style penalty scoring:
   - It scores PANOSE, Unicode/codepage range bits, name similarity, weight, width, ascent/descent,
     x-height and cap-height against an embedded dictionary of ~known MS fonts.
   - It also uses "like-font" groups (Arial≈Liberation Sans, Cambria≈Caladea, ...) and ships
     metric-compatible fonts.
   - The docx `fontTable` hints (panose1/sig/altName) are **no longer used**, and embedded docx fonts are
     not read.
6. **Rust.** No crate gives us a *document model* with Word-grade fidelity.
   - `ooxmlsdk` (generated from Open XML SDK, claims 5.4k-file round-trip) is the best candidate for a
     lossless schema/IO layer.
   - Everything else is lossy or unproven.
   - Recommendation: a quick-xml + zip reader into our own model that keeps unknown XML as opaque
     nodes, with ooxmlsdk optional for the less-edited parts.
   - For ODT, write a native reader/writer. Don't route it through DOCX.

---------------------------------------------------------------------------------------------------

## 1. Pipeline: how a file reaches the editor

### 1.1 x2t (core/X2tConverter)
`core/X2tConverter/src/lib/{docx,doc,odf}.h` define the conversion graph.

| Input | Path to the editor (`doct`) | Save path |
|---|---|---|
| .docx | `docx2doct_bin`: unzip → `BinDocxRW::CDocxSerializer::saveToFile` (OOXML → DOCY) | `doct_bin2docx`: `CDocxSerializer::loadFromFile` (DOCY → XML dir) → zip |
| .doc | `doc2doct_bin`: `COfficeDocFile::LoadFromFile` writes a **docx dir**, then docx → DOCY | `docx_dir2doc` returns `AVS_FILEUTILS_ERROR_CONVERT`: **no DOC export** |
| .odt | `odf2oot_bin`: unzip → `ConvertODF2OOXml` (OdfFile/Reader) → docx dir → DOCY | doct → docx → `Oox2Odf::Converter` (OdfFile/Writer) → odt |

So **ODT goes ODT → DOCX → internal** in both directions, and DOC goes DOC → DOCX → internal (import
only). `core/MsBinaryFile/DocFile/*Mapping.cpp` is a b2xtranslator-style port: FIB, CHPX/PAPX →
`CharacterPropertiesMapping`, `DocumentMapping`, and so on, emitting WordprocessingML.

Newer **"open on client"** path:
- `sdkjs/common/apiBase.js` `_getOpenCmd` sends `convertToOrigin`. x2t then just copies the original
  file as `origin.docx` (`CopyOOXOrigin` in `lib/common.h`).
- The browser is meant to parse the OOXML itself (`asc_docs_api.OpenDocumentFromZip` →
  `CDocument.fromZip`, `word/api.js:1503`).
- The Word `fromZip` implementation is **not in public sdkjs**; only Visio has one. The production path
  for Word is still x2t → DOCY.

### 1.2 OOXML reader (core/OOXML/DocxFormat)
- `DocxFormat/Logic/*.cpp` is a typed C++ object model (`CParagraph`, `CRun`, `CRunProperty`,
  `CParagraphProperty`, `CSdt`, `CTbl`, ...) built from `CXmlLiteReader`, a libxml2 pull reader.
- `CParagraph::fromXML` (`Logic/Paragraph.cpp:236ff`) handles `mc:AlternateContent` by recursing
  into the **first** `Choice`/`Fallback` that yields items and discarding the other branch.
- Unknown children fall through with **no else branch, so they are dropped**.
- `customXml` is commented out in Paragraph.cpp:303, Document.cpp:340, HeaderFooter.cpp:133 and
  Comments.cpp:93, so inline/block `w:customXml` *and its content* are skipped.
- `Logic/AlternateContent.cpp` keeps typed choice/fallback items, but `toXML()` returns `""`.

### 1.3 DOCY / Editor.bin
- Header: `"DOCY;v{N};{size};"` followed by base64 or raw bytes (`Serialize2.js:1916-1920`). The
  version history is in comments at `Serialize2.js:63ff`.
- Body: a table of contents of top-level tables. From `c_oSerTableTypes`: Signature, Info, Media,
  Numbering, HdrFtr, Style, Document, Other (theme), Comments, Settings, Footnotes, Endnotes,
  Background, VbaProject, App, Core, DocumentComments, CustomProperties, Glossary, Customs, OForm.
- Encoding: nested TLV. A type byte is followed by a length type (`c_oSerPropLenType`:
  Null/Byte/Short/Three/Long/Double/Variable) and the value.
- Enums: `c_oSerProp_rPrType`, `c_oSerProp_pPrType`, ... are duplicated in C++
  (`core/OOXML/Binary/Document/BinWriter/BinReaderWriterDefines.h`) and JS.
- Unknown types are skipped: `c_oSerConstants.ReadUnknown`.
- Naming is inverted in core:
  - `Binary/Document/BinWriter/BinaryWriterD.cpp` writes DOCY *from* OOXML (10.4k lines).
  - `Binary/Document/BinReader/*` reads DOCY and writes XML.
- Drawings are serialized with the **PPTX/DrawingML binary serializer** shared with the presentation
  editor ("all drawn objects are opened via presentations", v3).
- Unit conventions: older fields are mm doubles; newer fields are `*Twips` and `*Hps` integers
  (`Spacing_LineTwips`, `Ind_LeftTwips`, `PositionHps`, ...). The JS reader converts everything to
  **float millimetres** and points (`rPr.FontSize = halfpoints / 2`).

### 1.4 sdkjs deserialization
- `sdkjs/word/Editor/Serialize2.js` (17.7k lines) contains `BinaryFileReader` and the per-table readers
  (`Binary_pPrReader`, `Binary_rPrReader`, `Binary_DocumentTableReader`, ...). It builds `CDocument`,
  `Paragraph`, `ParaRun`, `CTable` and so on directly.
- The same file holds the writer used on save (`BinaryFileWriter`).

---------------------------------------------------------------------------------------------------

## 2. Document model (sdkjs/word/Editor)

| Concept | Class / file | Notes |
|---|---|---|
| Document | `CDocument` (`Document.js`, 29.5k lines) | `Content[]` of block elements (Paragraph, CTable, CBlockLevelSdt). Sections are attached to paragraphs (`Paragraph.SectPr`, i.e. the last paragraph of a section, as in OOXML). `SectionsInfo` indexes them. |
| Block container | `CDocumentContent` | Cells, headers/footers, footnotes, shapes' text bodies. |
| Paragraph | `Paragraph` (`Paragraph.js`, 21k lines) | `Pr` (direct CParaPr), `TextPr` (paragraph-mark run props, i.e. `w:pPr/w:rPr`), `Content[]` of inline containers: `ParaRun`, `ParaHyperlink`, `CInlineLevelSdt`, `ParaMath`, `ParaField` (simple fields), comment marks, bookmarks, permission/move ranges. Layout state lives on the paragraph: `Lines[]`, `Pages[]`, `CompiledPr` cache. |
| Run | `ParaRun` (`Run.js`) | `Pr` (CTextPr), `Content[]` of run elements (`Paragraph/RunContent/*.js`: Text, Space, Tab, Break, Drawing, FieldChar, InstrText, PageNum, FootnoteReference, ...). Track change info is `ReviewType`/`ReviewInfo` **on the run** (`revisions/review-info.js`). `w:ins`/`w:del`/`w:moveFrom`/`w:moveTo` wrappers are flattened into per-run review info (`Serialize2.js:11771ff`). Property changes go to `CTextPr.PrChange` and `CParaPr.PrChange`. |
| Table | `CTable` / `CTableRow` / `CTableCell` (`Table.js`, `Table/*.js`) | `TableGrid` (tblGrid), cell `GridSpan`, `VMerge`, table style + `TableLook`. |
| Styles | `CStyles`, `CStyle` (`Styles.js`) | `Default.{ParaPr,TextPr,TablePr,TableRowPr,TableCellPr}` = docDefaults. `Default.Paragraph` = id of the default paragraph style (Normal). |
| Numbering | `Numbering/*` (`CNumbering`, `CAbstractNum`, `CNum`, `CNumberingLvl`) | lvlOverride/startOverride, lvl pPr/rPr, lvl `pStyle` linkage. |
| Headers/footers | `HeaderFooter.js`, `Layout/Base.js` | Per section: default/first/even. Missing ones are **inherited independently for header and footer from previous sections** (`GetSectionHdrFtr`, Layout/Base.js:85). `titlePg` is per section; evenAndOdd is a document-level setting. |
| Footnotes/endnotes | `Footnotes.js`, `Endnotes.js`, `FootEndNote.js` | Footnote height is subtracted from the column `YLimit` while lines with references are laid out (`private_RecalculateLineCheckFootnotes`). |
| Comments | `Comments.js` | Range marks in paragraphs; `commentsExtended` maps paraId → done. |
| Fields | `Paragraph/ComplexField.js`, `ComplexFieldInstruction.js`, `FormulaParser.js`, `Field.js` | Complex fields are `fldChar` begin/separate/end run elements plus a stack (`complex-field-stack.js`). Simple fields become `ParaField`; **unknown simple-field types are unwrapped to their content (lossy)** (`Serialize2.js:11875ff`). PAGE and NUMPAGES have dedicated run elements (`para_PageNum`, `para_PageCount`) so they can be updated per page during layout. |
| Drawings | `Paragraph/ParaDrawing.js` | Inline vs anchored. Wrap types: none/square/tight/through/topAndBottom/behind/inFront. relativeFrom H/V. `LayoutInCell` is forced true for compat ≥ 15. |
| SDT | `StructuredDocumentTags/*` | Block and inline content controls, forms. |

### 2.1 Property resolution (precise)

**Paragraph properties** (`Paragraph.Internal_CompileParaPr2` → `GetCompiledInheritedPr`, Paragraph.js:11209-11350;
`CStyles.Get_Pr` / `Internal_Get_Pr`, Styles.js:8083-8450):

1. Base `Pr = {ParaPr, TextPr}`:
   - A paragraph **not** in a table or shape starts from `Styles.Default.TextPr/ParaPr`
     (docDefaults, already merged over hard-coded `InitDefault`).
   - A paragraph **in a table cell** starts from the cell's compiled table-style Pr instead. That Pr
     already contains docDefaults (`Get_Pr(styletype_Table)` copies `Default.*`) merged with:
     whole-table → band1/2Horz → band1/2Vert → lastCol → firstCol → lastRow → firstRow →
     BR → BL → TR → TL cell (`TableCell.Internal_Compile_Pr`, Table/TableCell.js:311-465).
   - Odd detail: firstCol banding counts only if the firstCol conditional style is non-empty
     (a Word quirk).
2. The pStyle is resolved. **If pStyle is absent, the default paragraph style (Normal) is used.**
   `Internal_Get_Pr` walks `basedOn` recursively, merging the **root first**, with cycle detection.
   - A style of the wrong type is treated as missing.
   - For each style in the chain that has `numPr`, the numbering level's pPr is merged **before** that
     style's own pPr. A missing lvl means 0; a missing numId inherits from the parent chain.
   - `numId = 0` in a style kills numbering **and sets ind.left = ind.firstLine = 0**
     ("Word treats numId 0 as no numbering and zeroes indents").
3. Numbering from **direct** numPr: `Pr.ParaPr.Merge(Numbering.GetParaPr(numId, lvl))`.
   - Lvl must be 0..8.
   - numId 0 on the paragraph cancels numbering and zeroes left/firstLine.
   - When numbering comes only from the style: Word does **not** look up the level by style.
     ONLYOFFICE uses `lvl` from the style's numPr, and only if that lvl's `pStyle` is the paragraph's
     style or one of its ancestors; otherwise numbering is dropped (Paragraph.js:11260-11302).
4. Direct pPr is merged (`Pr.ParaPr.Merge(this.Pr)`).
5. Tabs: `StyleTabs` = style tabs. The direct `w:tab val="clear"` entries remove style tabs
   (handled in tab lookup).
6. Context-dependent adjustments in `Get_CompiledPr` (Paragraph.js:10851-11114) — see §3.3:
   spacing collapse, contextualSpacing, border grouping (Brd.First/Last/Between when adjacent
   paragraphs have identical borders).

**Run properties** (`ParaRun.Internal_Compile_Pr`, Run.js:7302-7440):
1. Start from the paragraph's compiled `TextPr` (docDefaults → table style → paragraph style chain).
   The paragraph's direct `w:pPr/w:rPr` is **not** included: it applies only to the paragraph mark.
2. Merge the `rStyle` chain (`Get_Pr(rStyle, styletype_Character)`, basedOn root first; when rStyle is
   unset the default character style is used only if one is defined).
   - Exception: a Hyperlink style inside a HYPERLINK field inside a TOC is ignored.
3. Merge direct rPr.
4. Resolve theme colours (`Unifill.check(theme, colorMap)`) and theme fonts
   (`ReplaceThemeFonts(fontScheme)`):
   - `asciiTheme`/`hAnsiTheme`/`eastAsiaTheme`/`cstheme` override the explicit names.
   - `FontScheme.checkFont` maps `minorAscii`, `majorEastAsia`, ...
   - An empty theme slot falls back to minor-latin, then "Arial" (Drawings/Format/Format.js:10202).
   - **`w:themeFontLang` and per-script theme fonts (`<a:font script="Jpan">`) are not used.**
5. Numbering marker text props (`Paragraph.GetNumberingTextPr`, Paragraph.js:1981):
   paragraph compiled TextPr → paragraph-mark rStyle → paragraph-mark rPr (**except underline, which
   Word does not take from the mark**) → lvl rPr.

**Merge semantics.** `CTextPr.Merge` and `CParaPr.Merge` overwrite any field that is not `undefined`
(Styles.js:13309, 16411). There is no special handling of OOXML **toggle properties**
(b, bCs, i, iCs, caps, smallCaps, strike, dstrike, outline, shadow, emboss, imprint, vanish).
The spec (ECMA-376 §17.7.3) says that toggles in the style hierarchy XOR, and that direct formatting
sets absolutely. *Our engine should implement the spec rule and verify it against Word.*

**Hard defaults** when no docDefaults are present (`InitDefault`):
- Text: Times New Roman 10pt, auto colour.
- Paragraph: left, line 1.0 auto, spacing 0, `widowControl = true`, no borders.
- Table: cell margins 0.08"/5.4pt for compat ≥ 14. For compat ≤ 12 ONLYOFFICE uses 0.5pt, which looks
  like a typo-ish legacy value; verify it.

**Default tab stop:** 12.5 mm (`Styles.js:53`) when settings lack `w:defaultTabStop`. Word US uses
720 twips (12.7 mm).

---------------------------------------------------------------------------------------------------

## 3. Layout engine

### 3.1 Architecture and incremental recalculation
- **Page-by-page, column-by-column state machine.** `CDocument.Recalculate_Page` (Document.js ~3600)
  iterates block elements. Each element's `Recalculate_Page(pageIndexRelative)` returns a result code:
  - `recalcresult_NextElement`, `NextPage`, `NextLine`, `CurLine` (redo the line with new wrap ranges),
  - `CurPage` / `PrevPage` (redo the page, e.g. widow or keepNext),
  - `CurPagePara`, `ParaMath`, with `recalcresultflags_Column` for columns.
- **Incremental** (`private_Recalculate`, Document.js:2891-3230):
  1. **Fast run-range path** (`private_RecalculateFastRunRange`): all history changes hit one run and
     the line is unchanged, so only that range is re-shaped.
  2. **Fast paragraph path** (`Recalculate_FastWholeParagraph`): the paragraph re-lays out to the same
     number of pages and height.
  3. Otherwise a full recalc starts from the page containing the first changed element. The start
     moves backwards over preceding `keepNext` paragraphs (up to one page). It runs synchronously for
     about 2 pages, then continues on 10 ms timers (`ContinueRecalculationLoopTimer`).
  - Header/footer changes restart from the first section that uses that header.
- Paragraph line loop (`Paragraph_Recalculate.js:1004-1094`), 15 steps:
  widow check → fill wrap ranges (indents, float exclusions) → line break per range → line flags →
  **line metrics** → **line position** → bottom-bound / page-break check → float wrap re-check →
  baseline → justification → end checks → footnotes → endnotes.
- Units: all geometry is float mm. Positions are snapped to twips only for comparisons
  (`AscCommon.CorrectMMToTwips`; `MMToTwips` in tab logic: "bug 22586"). Text widths use fixed-point
  integers (`TEXTWIDTH_DIVIDER = 16384`).
  **Lesson: store twips/EMU integers and avoid float-mm drift.**

### 3.2 Line height and font metrics (the crucial part)
**Font metrics** (`sdkjs/common/libfont/file.js:1731-1805`, `SetFace`; FreeType compiled to wasm;
`fontManager.Mode = Word`, `IsUseWinOS2Params = true`):

```
asc  = OS2.usWinAscent;  desc = -OS2.usWinDescent;  gap = 0
if (OS2.fsSelection & 128 /*USE_TYPO_METRICS*/ || family == "Cambria Math")
    asc = sTypoAscender; desc = sTypoDescender; gap = sTypoLineGap
if (Mode == Word && OS2.ulCodePageRange1 & 0x1e0000)      // JIS, GB2312, Wansung, Big5 (bits 17-20)
    lineHeight = (asc - desc) * 1.3                        // CJK fonts: +30%
    descender  = desc - (asc - desc) * 0.15                //   split 15% below / 15% above
    ascender   = lineHeight + descender
else
    lineHeight = max(FT face->height /* hhea asc-desc+lineGap */, asc - desc + gap)
    ascender = asc; descender = desc
```

Then `CTextMetrics.Update` (Styles.js:15337):

```
Ascent  = min(ascender, height - |descender|)
Descent = |descender|
LineGap = max(0, height - ascender - |descender|)
```

Per run, the line's `TextAscent = Ascent + LineGap` and `TextDescent = Descent`
(Run.js:5274-5328). **The font's spare line gap sits above the ascent.**

Effects (font-table values are from memory of the MS fonts, not from the repo; verify them):
- Times New Roman: win 1825+443, hhea gap 87 → height 2355/2048 ≈ 1.15 em.
- Calibri: 2500/2048 ≈ 1.22 em.
- Metrics are taken **per font slot actually used in the run**. ONLYOFFICE takes the max over all font
  IDs used by shaped text in the run (`fontMap`). Spaces and the paragraph mark contribute their own
  ASCII/CS metrics as "non-visible" metrics.
- An empty line or empty paragraph uses the **paragraph-mark run properties** (`GetParaEndCompiledPr`),
  or the last run's metrics if the line ends without a paragraph end (Paragraph_Recalculate.js:1284-1340).
  This matches Word: an empty paragraph's height comes from the pilcrow's formatting.
- Inline images raise `LineAscent` (image height sits above the baseline, including the run's vertical
  offset).
- Superscript and subscript apply a y offset (`getYOffset`) that raises ascent or descent, *except* for
  exact line spacing.

**Line spacing rules** (`CParaLineMetrics.Recalculate_LineGap`, Paragraph_Recalculate.js:2994-3095):
- **auto** (`w:line/240` = multiplier m): `LineGap = (TextAscent + TextDescent) * (m - 1)`, added
  **below** the line (`Bottom += LineGap`; the next line's top = baseline + descent + LineGap). Values
  m < 1 shrink the line and clipping is enabled (`content-draw-state.js:111`).
- **exact** (value ≥ 1pt):
  - If ascent + descent > exact, the excess is removed from Descent − TextDescent first, then from
    Ascent − TextAscent, then proportionally from text ascent and descent.
  - If ascent + descent < exact, everything extra goes to the **ascent** (text sits at the bottom).
  - Glyphs are clipped. Vertical offsets are ignored in metrics.
- **atLeast:**
  - If ascent + descent < target, LineGap = target − (ascent + descent).
  - Then `UpdateLineGap` moves that gap **into ascent** ("Word positions text at the bottom of the
    line"), so the extra goes above the text.
  - A line with no text gets no extra.
- At paragraph end with no text on the line: Descent = 0 when the descent equals the text descent
  (Paragraph_Recalculate.js:1348).

**Line position** (`private_RecalculateLinePosition`, Paragraph_Recalculate.js:1388-1630):
- Baseline of the first line = top + spacingBefore (if applicable, §3.3) + top border space + width
  (or the "between" border when grouped) + Ascent.
- Line bottom = top + ascent + descent + LineGap. On the last line add spacingAfter and the bottom
  border (space + width), or only the between-border space when grouped.
- **Spacing-after may overflow the page:** if `Bottom > YLimit` by at most spacingAfter, Bottom is
  clamped to YLimit (Paragraph_Recalculate.js:1600).
- The page-break test uses `Bottom2`, which excludes LineGap and spacing after; table cells use the
  full bottom (1637-1686).
- A line is moved to the next page only if it is not the first line on the page (with exceptions for
  footnotes and for the first element of a section).
- compat ≤ 14: an empty line containing only a **column** break has zero height (1607-1617).

### 3.3 Paragraph spacing, contextualSpacing, keep rules
**Spacing between paragraphs** (`Paragraph.Get_CompiledPr`, Paragraph.js:10851-11114):
- **Collapse:** `cur.Before = max(prev.After, cur.Before) - prev.After`. The visible gap is
  `max(prevAfter, curBefore)`. *We should confirm this against Word with a test document.*
- `CalculateBefore`/`CalculateAfter` resolve `beforeLines`/`afterLines` (hundredths of a line) and
  pct values.
- **contextualSpacing:**
  - If the previous paragraph has the **same pStyle id** and the current paragraph has
    contextualSpacing → Before = 0.
  - If the previous paragraph has contextualSpacing and the same style → prev.After is treated as 0.
  - The same logic applies symmetrically for After and the next paragraph.
  - It also works across table cells: first/last paragraph vs the previous/next cell's paragraph.
  - It also works across block SDT boundaries.
- **Auto spacing** (`beforeAutospacing`/`afterAutospacing`, HTML-style): 0 between consecutive list
  items with the same style and numId. Before = 0 for the first paragraph in a container. In table cells
  the last paragraph's After = 0.
- Before a table: the full Before applies. Next element is a table or SDT: After is collapsed against
  that element's first paragraph only when contextualSpacing applies and the style is the same.
- Frames (`framePr`) are skipped when finding previous and next paragraphs.

**Spacing-before at the top of a page** (`private_CheckNeedBeforeSpacing`, Paragraph_Recalculate.js:2605):
- Spacing before is applied on a paragraph's first page only if one of these holds:
  - the previous element ended on the same page;
  - the previous element is not a paragraph;
  - the previous element has a section break;
  - it is the first page of a section (not the first section);
  - the paragraph is in a table cell or a non-document container;
  - compat ≤ 14 with `pageBreakBefore`.
- Otherwise it is **suppressed at the top of a page** (Word's "suppress space before at top of page").

**pageBreakBefore** (`private_RecalculatePageBreak`, Paragraph_Recalculate.js:838):
- It does **not** break when the paragraph is the first element of the document or section.
- It does not break when the previous paragraph carries a non-continuous section break, or a
  continuous one with a different page size.
- An empty paragraph carrying a section break never triggers a page break.

**Widow/orphan control:**
- Only in the main document (`Parent instanceof CDocument`) and only on the paragraph's 2nd page
  (`CurPage == 1`). Paragraphs spanning 3+ pages are not protected after page 2.
- *Orphan:* if moving a line to the next page leaves exactly one line of this paragraph on the page,
  record `WidowControl(para, CurLine-1)` and re-lay out the page (`recalcresult_CurPage`), so the
  paragraph starts on the next page (`private_RecalculateMoveLineToNextPage`, 2521-2542).
- *Widow:* when the first line on a new page is the paragraph's last line, re-lay out the previous page
  so that one more line moves over. If the paragraph had only ≤ 2 lines on the previous page (so pulling
  one line would orphan the other), or a drawing is anchored in the moved lines, the whole paragraph moves
  instead (Paragraph_Recalculate.js:1892-1931).
- Both checks are skipped with multi-column layouts that contain wrapping drawings.

**keepLines:** if a paragraph would split and it is not the first element, restart it at line 0 on the
next page. compat ≤ 14 does this only outside tables; compat ≥ 15 also inside tables.

**keepNext** (`CDocumentContentElementBase.RecalculateKeepNext`, DocumentContentElementBase.js:324):
- Detection happens *after the fact*. When element E starts on a new page with an empty first page part
  and the previous element(s) have keepNext, walk back the chain of keepNext elements. Stop at section
  breaks or at elements that don't need it.
- Then set `RecalcInfo.KeepNext(head, E)` and return `PrevPage`. The chain head then starts on a new
  page (`private_RecalculatePageBreak`, 908).
- keepNext on table rows is supported (`private_IsRowWithKeepNext`). keepNext inside table cells is not.

### 3.4 Line breaking, tabs, justification
- Greedy word wrap per range (`Run.Recalculate_Range`). Break opportunities: after a space, after
  `-`/U+2014, and between CJK ideographs (`CRunText.private_IsSpaceAfter`/`IsSpaceBefore`).
- Kinsoku-style rules come from the `g_aPunctuation` flags (`CanBeAtBeginOfLine`/`CanBeAtEndOfLine`).
  NBSP never breaks. This is **not UAX #14**.
- Long words are split by `FindLineBreakInLongWord`. Optional auto-hyphenation uses hyphenationZone
  and consecutiveHyphenLimit; compat ≥ 15 forces the default zone.
- **Justify in compat ≥ 15 condenses spaces** before wrapping (`wrap-recalc-state.js:936`):
  spaces may shrink by up to 25%, with coefficient `1 - 0.25*min(12.5mm, overflow)/12.5mm`.
  This is the Word 2013+ behaviour.
- **Tabs** (`private_RecalculateGetTabPos`, Paragraph_Recalculate.js:2355):
  - Custom tabs are offset from the column start. An implicit left tab at `ind.left` is inserted
    (hanging-indent behaviour). The first tab with position > X wins; for numbering tabs, ≥ X.
  - Otherwise default tabs are multiples of `defaultTabStop` from the column start.
  - If X < ind.left, the next stop is ind.left.
  - A tab that starts inside the line but ends past the right margin is clamped to the margin when
    `ind.right ≤ 0` (Word bug-compat).
  - compat ≤ 14: a right/center/decimal tab beyond the right edge extends the line limit to 558.7 mm
    (Word 2010 quirk) (Run.js:4630-4675). compat ≥ 15 differs again (Run.js:5456).
  - Tabs are compared in **integer twips**.
- First-line indent after wrap-excluded empty ranges: compat ≥ 15 uses `max(firstLine, 0)`; older modes
  use a hanging-aware value (Paragraph_Recalculate.js:2274-2286).

### 3.5 Tables (Table/TableRecalculate.js)
`private_RecalculateGrid` (254ff):
1. **Fixed pass:**
   - Start from `w:tblGrid` (adjusted to cells).
   - Widen grid columns so that each `tcW` (dxa or pct of the available width, plus cell spacing) fits.
     It only ever grows. Missing columns get 20 mm. gridBefore/After widths are honoured.
   - If `tblW` is set (dxa or pct) and differs, scale all columns proportionally
     (`Internal_ScaleTableWidth`). If the minimum width exceeds the sum, scale up.
2. **Autofit pass** (only if `tblLayout` is autofit, or the outer table is autofit):
   - Compute per-column `minMargin`, `minContent`, `maxContent`, `preferred`, `minNoPref`
     (`private_RecalculateGridMinContent`). Each is capped at **558.7 mm** ("as Word").
   - maxTableW = page/column width − tblInd (with offset corrections), or `tblW` if it is larger.
   - If Σmax ≤ available, use max widths. Otherwise distribute between min and max.
3. Row heights: auto, atLeast and exact (`trHeight` hRule).
   - Exact rows clip.
   - Header rows (`tblHeader`) repeat. compat ≥ 15 has different header-on-next-page rules
     (TableRecalculate.js:3411).
   - `cantSplit`. vMerge spans are resolved at page ends (`private_RecalculateLastRowVMergedCells`).
   - Vertical text cells: compat ≤ 14 differs (3514).
4. Borders use a conflict resolution step (`private_RecalculateBorders`) that matches Word's
   cell-vs-table border precedence.
- compat ≤ 14: the table's X is offset by the first cell's left margin, so text aligns with the
  surrounding text (Table.js:2708 `GetTableOffsetCorrection`). Inline tables also avoid floats
  (Table.js:3250).

### 3.6 Word-compat switches they emulate
- `compatibilityMode` (11/12/14/15, from `w:compatSetting name="compatibilityMode"`). When absent the
  default is `document_compatibility_mode_Current = Word12`. Behaviour gated on it:
  - keepLines inside tables (≥ 15);
  - tab past right margin (≤ 14 vs ≥ 15);
  - justification space condensing (≥ 15);
  - default hyphenation zone (≥ 15);
  - first-line indent in wrapped ranges;
  - empty column-break line height (≤ 14);
  - pageBreakBefore + spacing before (≤ 14);
  - numbered empty paragraphs count as non-empty (≤ 14, DocumentContent.js:1445);
  - headers/footers limited to half the page (≤ 14) vs unlimited (≥ 15) (HeaderFooter.js:1757);
  - float wrap in headers (≥ 15);
  - `layoutInCell` forced (≥ 15);
  - behindDoc handling;
  - table offset correction (≤ 14);
  - table header repetition;
  - min/max content including firstLine (≥ 15);
  - wrap line top/bottom (≥ 15, Paragraph_Recalculate.js:1733).
- Flags read from settings: `balanceSingleByteDoubleByteWidth`, `ulTrailSpace`,
  `doNotExpandShiftReturn`, `useFELayout`, `splitPgBreakAndParaMark` (Serialize2.js:17038-17063).
  Everything else in `w:compat` is **ignored and dropped on save**.
- On save they **always write**: compatibilityMode (forced to 15 unless "isCompatible"),
  `overrideTableStyleFontSizeAndJustification=1`, `enableOpenTypeFeatures=1`, `doNotFlipMirrorIndents=1`,
  plus the five flags above (Serialize2.js:7317-7339). A Word 2003-mode document therefore silently
  becomes Word 2013 mode on save, which changes layout in Word.

---------------------------------------------------------------------------------------------------

## 4. Fonts

### 4.1 Font slot selection (w:rFonts ascii/hAnsi/eastAsia/cs)
`word/Editor/Paragraph/Run/FontClassification.js` is a 3×64K lookup table per code point. It follows
MS document DR 09-0040, plus empirical rows for Indic, Thai and Georgian. There are three columns:
default, `w:hint="eastAsia"`, and hint=eastAsia with `w:lang eastAsia = zh`. Rules:
- 0000-007F → ascii.
- 00A0-00FF → hAnsi. Some symbols become eastAsia under the eastAsia hint; under zh, accented vowels
  do too.
- 0100-02AF, 1E00-1EFF → hAnsi, but eastAsia under zh.
- 02B0-04FF and 2000-27BF → hAnsi, but eastAsia under the eastAsia hint.
- Hebrew/Arabic/Syriac/Thaana and Arabic presentation forms → **ascii slot**.
- CJK, kana, Hangul, full-width forms → eastAsia.
- PUA E000-F8FF → ascii, or eastAsia with the hint.
- Supplementary planes: CJK Ext-B and compatibility → eastAsia; math alphanumerics → ascii; the rest →
  hAnsi.
- **If the run has `w:cs` or `w:rtl`, every non-EA character uses the cs slot**, together with
  bCs/iCs/szCs (`CTextPr.GetFontInfo`, Styles.js:15291).
- East Asian characters ignore cs/rtl when the hint is eastAsia.

### 4.2 Substitution when a font is missing
- `core/DesktopEditor/fontengine/ApplicationFontsWorker.cpp` scans installed fonts and writes
  `AllFonts.js`. For each face it records: name(s), path, face index, bold/italic, fixed-pitch, PANOSE,
  ulUnicodeRange1-4, ulCodePageRange1-2, weight, width, family class, avg char width, ascent, descent,
  lineGap, xHeight, capHeight and fsType. It also builds per-Unicode-range "font for this range"
  tables with a priority list: Arial, Times New Roman, Tahoma, Cambria, Calibri, Verdana, Georgia,
  Open Sans, Liberation Sans, ..., Carlito, Segoe UI, SimSun, MS Gothic, ...
- `sdkjs/common/libfont/map.js` holds the **embedded font dictionary** (`FD_FontDictionary`). It is a
  base64 blob of properties for several hundred well-known Windows and Office fonts, so a *missing*
  requested font still has known PANOSE/ranges/metrics (`CorrectParamsFromDictionary`).
- Every installed face is scored by `CFontSelect.GetPenalty`, which mirrors the Windows font mapper
  (map.js:859-1262; C++ twin `CFontList::GetFontBySelect` in `fontengine/ApplicationFonts.cpp`):
  - PANOSE: digit 0 (family kind) ×1000, others ×100 per difference.
  - Unicode/codepage coverage (`GetSigPenalty`): weight 10 per missing range, or 50 if the PANOSE
    penalty is already ≥ 1000. Some "main" ranges have weight 3000.
  - Fixed pitch: requested fixed but candidate proportional = 15000; the reverse = 350.
  - Name:
    - exact = 0;
    - equal ignoring case/space/`-`/`,` = 100;
    - "like fonts" group = 999;
    - substring = 1000, or 700 if also a like font;
    - prefix = 2000 + 10×Δlen;
    - otherwise 10000.
    - `altName` is also tried.
  - Width ×50; weight 3 per 10 units; italic 4; bold 1; family class mismatch 50; charset absent
    65000.
  - Avg width ×4, ascent/descent/lineGap /10, xHeight/capHeight /20.
  - For Cambria Math only the name penalty is used.
- "Like font" groups: {Cambria Math, Asana Math, XITS Math, Latin Modern}, {Symbol/Wingdings →
  OpenSymbol (with glyph remap tables)}, {Arial, Liberation Sans, Helvetica, Nimbus Sans L},
  {Times New Roman, Liberation Serif}, {Courier New, Liberation Mono}, {Segoe, Segoe UI},
  {Cambria, Caladea}. Calibri→Carlito relies on PANOSE and metrics plus the fonts shipped in
  ONLYOFFICE `core-fonts`.
- Per-character fallback when the chosen font lacks a glyph: `CFontByCharacter.getFontBySymbol`
  (`ranges.js`) picks a font that supports the character's Unicode range, using the priority list.
- **Layout uses the substitute's real metrics** (whatever FreeType loads). Fidelity therefore depends on
  shipping metric-compatible clones.
- Things they do **not** do anymore:
  - `FontProcessor::setFontTable` and `getFont` return early ("font matching moved to js"), so docx
    `w:fontTable` hints (`w:panose1`, `w:sig`, `w:family`, `w:charset`, `w:altName`) are unused for
    matching (DocWrapper/FontProcessor.cpp).
  - No `w:embedRegular`/`embedBold` support: grep finds nothing in core/OOXML. Embedded fonts in docx
    are ignored. sdkjs has an "embedded font" prefix mechanism, but it is not fed from docx.
  - No `themeFontLang` or script-specific theme fonts.
- Shaping uses HarfBuzz (`core/DesktopEditor/fontengine/TextShaper.cpp:660ff`, compiled to wasm for
  JS). **`liga`, `clig`, `hlig`, `dlig` and `kern` are disabled by default.** They are enabled only via
  `w14:ligatures`, and ligatures are forced on for Arabic and Syriac. This matches Word, which does not
  kern or ligate unless asked. `w:kern` itself is not supported in sdkjs.

---------------------------------------------------------------------------------------------------

## 5. Round-trip preservation (what is lost)

The architecture is OOXML → typed C++ DOM → DOCY → JS model → DOCY → typed C++ DOM → **freshly
generated XML**. Nothing is copied through byte for byte, except media, VBA and a few opaque parts
(customXml *parts* such as `customXml/item1.xml` are preserved via `c_oSerTableTypes.Customs`).
Concrete losses found:

| Item | Where it is lost |
|---|---|
| Unknown elements anywhere in body XML | `CParagraph::fromXML` and others have no fallback, so they are dropped at parse time |
| `w:customXml` (inline/block) **and its content** | commented out in Paragraph.cpp:303, Document.cpp:340, HeaderFooter.cpp:133 |
| `w:smartTag`, `w:dir`, `w:bdo` wrappers | flattened (children kept) in BinaryWriterD.cpp:3719-3733 |
| `mc:AlternateContent` | Paragraph level: first branch that yields content is kept. Run level: first Choice item written via the PPTX drawing serializer, Fallback only if Choice fails (BinaryWriterD.cpp:6976-7000). The original AC envelope and the other branch are never re-emitted. |
| Underline style (double/wavy/dotted/...) | sdkjs reads `rPr.Underline = (val !== None)`, a bool (Serialize2.js:10163), so it is saved as single |
| `w:w` (char scale), `w:kern`, `w:eastAsianLayout`, rPr `w:snapToGrid` | core writes them to DOCY (CompressText/Kern/EastAsianLayout, BinaryWriterD.cpp:853, 934, 940), but the sdkjs `c_oSerProp_rPrType` reader ignores 44/56/57, so they are dropped on save |
| `w:em`, `w:effect`, `w:fitText`, `w:emboss`, `w:imprint`, `w:outline`, `w:shadow` (legacy), `w:noProof`, `w:webHidden`, `w:specVanish`, `w:bdr` (run border), `w:u w:color` | not in the DOCY rPr enum |
| pPr: `textAlignment`, `textDirection`, `adjustRightInd`, `autoSpaceDE/DN`, `kinsoku`, `wordWrap`, `overflowPunct`, `topLinePunct`, `mirrorIndents`, `suppressAutoHyphens`, `suppressOverlap`, `divId`, `ind/@leftChars/@firstLineChars/@hangingChars`, `ind/@start/@end` (bidi-aware) | not in the DOCY pPr enum |
| Compat settings other than the 5 flags plus compatibilityMode | dropped. compatibilityMode is rewritten to 15 by default |
| Simple fields of unknown type | the field is unwrapped to its result text |
| docx embedded fonts | ignored |
| ODT specifics | lost in ODT→DOCX. Example: `fo:line-height="normal"` → `w:line=240 exact` (12pt exact!); `style:line-spacing` (leading) → `auto` with `240 + 20*pt`, mixing units (OdfFile/Reader/Format/style_paragraph_properties_docx.cpp:389-416) |
| Revisions on unsupported props | `PrChange` only covers modelled properties |

What *is* preserved:
- `w14:paraId`, for comment threading (BinaryWriterD.cpp:4092).
- Comments extended/ids/extensible, including `extLst` in commentsExtensible (8944).
- Bookmarks and move ranges (including `displacedByCustomXml`), permissions, SDTs (rich), fields
  (complex), footnotes/endnotes, sections, headers/footers, numbering, styles (incl. latent styles,
  qFormat, ...), theme, settings subset, glossary document, VBA, app/core/custom properties, OForm data.

---------------------------------------------------------------------------------------------------

## 6. Other DOCX-fidelity lessons

- **Units:**
  - twips (1/20 pt) for most lengths;
  - half-points for `w:sz` and `w:kern`; `w:position` is in half-points too (signed);
  - eighths of a point for border `w:sz`; points for border `w:space`;
  - 240ths of a line for `w:spacing/@line` when lineRule is auto;
  - hundredths of a line for `beforeLines`/`afterLines`/`*Chars`;
  - fiftieths of a percent for `pct` widths (5000 = 100%);
  - EMU (914400/inch, 12700/pt) for DrawingML;
  - degrees ×60000 for rotation.
  
  ONLYOFFICE converts to float mm on load and keeps adding "MMToTwips" comparisons to fix drift.
  **Keep raw integer units in the model.**
- **Theme:**
  - Colours: `w:color/@themeColor` with `themeTint`/`themeShade` (hex 0-255) via `w:clrSchemeMapping`
    in settings (ONLYOFFICE reads it into `clrSchemeMap`, Serialize2.js:17000ff).
  - Fonts: `*Theme` attributes override explicit names. Empty theme EA/CS slots fall back to minor
    latin in ONLYOFFICE; Word uses the script table chosen by `w:themeFontLang`.
- **Paragraph mark formatting matters for layout:** the height of empty paragraphs and of the last line
  after a break comes from the pilcrow rPr. The numbering marker gets mark rPr minus underline.
- **Borders between paragraphs:** paragraphs with identical border settings form a group. The top border
  is drawn only on the first paragraph and the bottom only on the last; `w:between` goes in between.
  `Brd.Space` counts even when the border is `none` (Paragraph_Recalculate.js:1390).
- **Section breaks:** the sectPr lives in the last paragraph's pPr, and the final sectPr in body. A
  continuous break with a different page size acts like a page break. Header/footer inheritance is per
  type and walks backwards. The empty paragraph that carries a section break has special pagination
  rules.
- **Fields:** keep the instruction text plus the result runs verbatim, and re-evaluate PAGE and NUMPAGES
  at layout time. Treat TOC, REF and others as cached results unless the user updates them.
- **Track changes:** ONLYOFFICE flattens ins/del into run attributes; para-mark revisions are separate.
  For round-trip, keep the `w:id`, author, date and `w:rsid*` values.

---------------------------------------------------------------------------------------------------

## 7. Rust crate survey (brief, Dec 2026, crates.io metadata and READMEs)

All claims below are self-reported in the projects' READMEs and have not been verified.

| Crate | Version / updated | What it is | Round-trip verdict |
|---|---|---|---|
| `ooxmlsdk` (KaiserY) | 0.16.0, 2026-12-10, MIT/Apache | Typed schema structs generated from the .NET Open XML SDK metadata. Lazy parts, raw passthrough for unloaded parts, optional `mce` (AlternateContent) processing, flat-OPC. README claims 5477/5477 round-trip passes over POI, LibreOffice, Open-XML-SDK, Pandoc and ClosedXML corpora, and that schema extension/wildcard content is preserved. | **Best candidate for the lossless I/O layer.** Schema-shaped API, not a document model. Pre-1.0. "Unknown-element DOM editing not yet exposed". Needs evaluation of compile time and binary size (generated code). |
| `docx-rs` (bokuweb) | 0.4.22, 2026-07 | Writer-first model; `read_docx` into the same model | Lossy: its own README says OOXML support is not exhaustive. Fine for generation only. |
| `docx-rust` (cstkingkey) | 0.1.11, 2026-01 | Hard-coded structs plus `hard-xml` | Lossy for unknown content. |
| `rdocx` (tensorbee) | 0.17.0, created 2026-02 | Claims full stack: model, layout, PDF, "retain unknown safe producer XML byte for byte", ODT/HTML export | Very new and fast-moving. Worth a spike to test its preservation claims, but too young to depend on. Its layout fidelity vs Word is unknown. |
| `office_oxide` | 0.1.17, 2026-11 | Fast text extraction plus IR | Extraction only. |
| `docx-lite`, `ooxml` (zitsen) | — | Extraction / old | No. |
| ODT: `ferrodoc-odt`, `weavon-odt`, `rust-odf`, `duke-odf`, `quarb-text-odt` | 2026 | Pandoc-AST or reader-level converters | Lossy. **No serious ODF round-trip crate exists.** |

**Recommendation:** write our own layer on `quick-xml` + `zip`.
- Optionally use `ooxmlsdk` for parts we rarely edit (settings, theme, fontTable, app/core, chart
  parts), or as a reference for enumerations.
- The body model must be ours, because it has to serve layout, editing, CRDT/undo and ODF.

---------------------------------------------------------------------------------------------------

## 8. Recommended architecture for our DOCX/ODT layer

1. **Package layer:** OPC zip and relationships.
   - Keep every part's original bytes.
   - On save, write untouched parts verbatim.
   - Re-serialize only the parts we changed. Content types and relationships are edited, not regenerated.
2. **XML layer:** a quick-xml based parser into a lightweight lossless tree (or event list) that keeps:
   - namespace prefixes and declarations (including `mc:Ignorable`);
   - attribute order;
   - unknown elements and attributes;
   - comments and PIs.
   
   Edited parts are re-emitted from the semantic model. Every model node carries `extra: Vec<RawNode>`
   or `extra_attrs` slots so unknown XML is replayed in place (same parent, same relative order).
   Treat `mc:AlternateContent` as one opaque node with the chosen branch parsed for layout. If the user
   doesn't touch it, write the original back.
3. **Semantic model** (format-neutral core with format-specific "foreign" bags):
   - Blocks: paragraph/table/SDT.
   - Inlines: run/field/bookmark/comment marks/drawing.
   - Sections, styles, numbering, notes, comments, revisions.
   - Properties are stored **sparse, as raw OOXML-native integers/enums** (`Option<T>` per property),
     plus unknown children. Use full enums: underline has ~18 kinds; also `w:w`, `w:kern`, `w:em`, ...
4. **Resolver:**
   - Precompute a "computed style" cache keyed by (pStyle, numPr, table-cond-mask, rStyle).
   - Follow the cascade in §2.1, but implement **toggle-property XOR** (verify with Word tests).
   - Handle `numId=0` indent zeroing, the numbering lvl/pStyle linkage, table conditional formatting
     order (§2.1) and theme font/colour resolution with `themeFontLang`.
5. **Layout (parley/swash):**
   - Port the *rules*, not the code: §3.2 metric recipe (win metrics, USE_TYPO_METRICS, max with hhea,
     CJK ×1.3, gap above), §3.3 spacing/keep/widow semantics, §3.4 tab rules, §3.5 table grid.
   - Implement compat switches behind a `CompatProfile { mode: 11|12|14|15, flags }` read from settings.
     **Never rewrite compatibilityMode on save.**
   - Layout incrementally per paragraph with cached line boxes. Re-paginate from the first dirty page and
     stop when a page's start state (element index, line index, footnote state, keep chain) matches the
     cached one.
   - Turn off kern and ligatures by default. Snap line positions to twips the way Word does.
6. **Fonts:**
   - Ship metric-compatible fonts: Carlito, Caladea, Liberation, plus Noto CJK for EA.
   - Build a penalty-based matcher (§4.2) using an embedded table of MS font properties *and* the
     document's `fontTable` (`w:panose1`, `w:sig`, `w:altName`), which ONLYOFFICE ignores.
   - Read obfuscated embedded fonts (`w:embedRegular` with `w:fontKey`).
   - Optionally keep the original font's advance-width/metric table so a substitute can be metrically
     coerced (scale x-advances) when no clone exists.
7. **ODT:**
   - Write a native ODF reader/writer mapped onto the same model. ODF paragraph/text properties, style
     inheritance (`style:parent-style-name`, `style:default-style`, automatic vs common styles), list
     styles and `text:list` structure map reasonably well.
   - Keep ODF-only attributes in the foreign bag.
   - **Don't** convert via DOCX: ONLYOFFICE's ODT→DOCX mapping loses semantics such as line-height
     normal and leading.
   - ODF layout semantics differ from Word: no spacing collapse (sum, depending on
     `AddParaTableSpacing`), and different font line-height rules (`font-independent-line-spacing`).
     Implement them as a separate CompatProfile.
8. **DOC:** defer. If needed, start with import only, either via an external converter (LibreOffice
   headless) or a port of the b2xtranslator mapping approach.
9. **Testing:**
   - Build a corpus round-trip harness: XML-canonical diff of docx → model → docx, which must be empty
     for untouched parts.
   - Add a layout regression suite against Word-rendered PDFs (line-break positions and page breaks),
     with ONLYOFFICE as a secondary oracle.

---------------------------------------------------------------------------------------------------

## 9. Key file index

- Pipeline:
  - `core/X2tConverter/src/lib/docx.h`, `doc.h`, `odf.h`, `common.h` (CopyOOXOrigin)
  - `core/OOXML/Binary/Document/BinWriter/BinaryWriterD.cpp` (OOXML→DOCY)
  - `core/OOXML/Binary/Document/BinReader/*.cpp` (DOCY→OOXML)
  - `core/OOXML/Binary/Document/BinWriter/BinReaderWriterDefines.h` (TLV enums)
- OOXML DOM: `core/OOXML/DocxFormat/Logic/{Paragraph,Run,RunProperty,ParagraphProperty,AlternateContent,Sdt,Table}.cpp`
- DOC: `core/MsBinaryFile/DocFile/*Mapping.cpp`
- ODF: `core/OdfFile/Reader/Converter/*` (odf→docx), `core/OdfFile/Writer/Converter/DocxConverter.cpp` (docx→odf)
- sdkjs model and IO: `sdkjs/word/Editor/Serialize2.js`, `Document.js`, `Paragraph.js`, `Run.js`,
  `Styles.js`, `Table.js`, `Table/TableCell.js`, `Numbering/*`, `HeaderFooter.js`, `Layout/Base.js`,
  `revisions/*`, `Paragraph/ComplexField.js`
- Layout: `sdkjs/word/Editor/Paragraph_Recalculate.js`, `Run.js` (Recalculate_Range / LineMetrics),
  `Paragraph/recalc/wrap-recalc-state.js`, `Table/TableRecalculate.js`, `DocumentContentElementBase.js`
  (keepNext), `Document.js:2891ff` (incremental)
- Fonts: `sdkjs/common/libfont/{file.js (metrics), map.js (substitution), ranges.js (per-char fallback), textmeasurer.js, engine.js}`,
  `sdkjs/word/Editor/Paragraph/Run/FontClassification.js` (rFonts slots),
  `core/DesktopEditor/fontengine/{ApplicationFonts.cpp, ApplicationFontsWorker.cpp, TextShaper.cpp}`
- Settings/compat: `sdkjs/word/Editor/DocumentSettings.js`, `Serialize2.js:7317ff, 17038ff`, `sdkjs/common/commonDefines.js:3732`
