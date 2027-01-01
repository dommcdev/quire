# What Word documents use

Which Word features to measure first, and what we already know about each. Counted on 28 December 2026 for phase 1 of [PLAN.md](../PLAN.md). Everything here is a total or a general description. Raw counts and scripts are in the local lab, `quire-corpus/census/`.

## In short

- **The common set is 156 features.** Together they fully cover 90% of 906 sampled web documents. We saw 194 features that affect layout.
- **90% leaves little out.** A typical document uses 26 features, and nearly every document has a rare one. Expect no document to be fully covered until dozens of features are done.
- **Status of the 156:** 36 measured, 116 partly measured, 4 unknown. None is confirmed exact, because earlier experiments allowed 0.75 pt sideways and 0.4 pt up or down.
- **Single features work, combinations don't yet.** Most experiments on one feature match in 99–100% of cases. The mixed sets match in 64% (pages) and 54% (tables).

## Sources

| Source | Documents | Leans toward | Misses |
| --- | --- | --- | --- |
| Web DOCX | 613 (1 couldn't be parsed) | Forms, notices and handouts from public bodies, schools and clubs | Private letters, drafts, tracked changes, comments |
| Web DOC | 293 | The same, older | The same. Word converted them to DOCX for counting |
| Made by Word | 24 | Word's blank document and its 23 installed templates | Real content |
| Microsoft's online templates | 200 | Designed résumés, flyers and letters | Long text, languages other than English |
| Research files (Zenodo) | 115 | Papers, questionnaires and supplements | Office documents |

The ranking and the common set use the two web samples, one document per site. The other sources are reported separately below. LibreOffice's test files aren't counted, since they reproduce bugs rather than typical use.

## How it was counted

- A feature counts only if the document uses it. Unused styles and definitions don't. Fonts, sizes and spacing are resolved through styles, themes and defaults.
- We checked 1,358 paragraphs in 27 documents against Word itself. 12 of 18 properties agreed everywhere, and the others were off by one or two paragraphs. Tables, sections, floating objects and notes agreed in all 60 documents checked.
- Saving 60 DOCX files as DOC and back kept all but about 20 of 1,621 feature uses, apart from compatibility settings and the drawing format. Those are therefore not counted for DOC.
- The document that couldn't be parsed stays in every total and counts as uncovered.
- Features that only change drawing are left out of the common set: colours, shading, highlighting, underlining, strikethrough, text and picture effects, links, content controls and comments. Underlines and text colour each appear in 50% of documents, so pixel tests still need them. Including all of them raises the set from 156 to 171.
- Rare features carry the most uncertainty. Choosing the set from a random half of the documents covers 86% of the other half.

## Coverage

A document is covered only if every layout feature it uses is in the set. "Feature uses" counts each feature once per document.

| Most common features | 20 | 40 | 60 | 80 | 100 | 120 | 140 | 156 | 170 | 194 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Documents fully covered | 0% | 3% | 11% | 25% | 40% | 61% | 77% | 90% | 95% | 99.9% |
| Feature uses covered | 45% | 67% | 82% | 90% | 94% | 97% | 99% | 99.6% | 99.8% | 100% |

- **Feature uses bend at about 80 features.** After that each new feature adds little.
- **Documents have no such bend.** Coverage barely moves before 70 features, then rises steadily and levels off after 160.
- Dropping features one at a time, instead of by rank, doesn't give a smaller set for 90%.
- With today's knowledge, no document uses only measured features. 80% use only measured or partly measured ones.

**Suggestion:** keep 90% as the goal and work down the ranking. Track feature uses until about the 80th feature, then fully covered documents.

**Fonts come on top of this.** Documents name 269 fonts. If a document's fonts must be covered too, the set covers 57% with the 10 most used fonts, 74% with 50 and 80% with 100.

## The other sources

| Source | Fully covered by the common set | Used more than on the web | Left out of the set |
| --- | --- | --- | --- |
| Word's own documents | 58% (14 of 24) | Different first header 83%, content controls 88%, text boxes 71%, all capitals 50%, turned text in shapes 25% | Turned text in shapes, SmartArt |
| Online templates | 95% | Grouped objects 48%, percent-width tables 53%, pictures behind text 48%, content controls 78% | Charts |
| Research files | 72% | Page number restarts 39%, superscript 27%, Greek 20%, subscript 13% | Equations 9%, table cell spacing 5%, charts 4% |

- The common set suits office documents and templates. Research files mostly need equations as well.
- Aptos appears in 8% of research files and 3% of web documents, so new documents already use it.

## Common values

| | Share of web documents |
| --- | --- |
| Fonts named | Times New Roman 41%, Calibri 32%, Arial 29%, Cambria 5%, Verdana 4%, Aptos 3%, Arial Narrow, Symbol and Wingdings 3% each |
| Fonts in Word's PDFs | Arial 65%, Times New Roman 55%, Calibri 49%, Symbol 25%, Cambria 9%, Wingdings 8%, Courier New 7%, Verdana 6%, Aptos 4% |
| Sizes | 12 pt 66%, 11 pt 51%, 10 pt 41%, 14 pt 40%, 9 pt 23%, 16 pt 23% |
| Main line spacing | single 63%, 1.15 11%, 1.08 7%, 1.5 6%, 1.16 1% |
| Space after used | none 93%, 8 pt 22%, 10 pt 21%, 6 pt 17%, 12 pt 10%, automatic 9% |
| Paper | A4 70%, Letter 23%, A4 landscape 4% |
| Compatibility mode | 15 47%, binary DOC 32%, 14 11%, 12 5%, not stated 5%, 11 1% |
| Sections | one 89%, two 5%, three or more 7% |
| Main language | English 33%, Russian 8%, Italian 6%, German 5%, Polish 4%, French 4%, Chinese 3%, Czech 3%, Dutch 3% |
| Scripts | accented Latin 48%, Cyrillic 10%, Chinese characters 8%, kana 2%, Arabic 2%, Greek 1% |
| Fields | page number 29%, page count 7%, form field 4%, contents table 2%, cross-reference 2% |
| Pictures | PNG 29%, JPEG 21%, EMF 4%, WMF 3% |

- **Used together:** East Asian text comes with a line grid, indents in characters and automatic gaps, about 12 times as often as by chance. Text boxes mostly sit in front of the text, merged cells go across and down in the same table, and kerning comes with ligature settings.
- **Fonts missing here:** 41% of web documents name a font this machine lacks, such as Aptos, Arial Narrow, Tahoma, Symbol, Wingdings and the East Asian fonts.
- **Aptos** is used by few web documents, but it's Word's default for new ones, along with kerning, ligatures and 1.16 line spacing.

## Font data

A font's widths, line heights, kerning, ligatures and underline come from Word's data for it, whichever font draws the text. `tools/gen-word-fonts.py` reads them from Word's own files; `tools/font_setups.py` checks that two font setups give the same layout.

| Source | Fonts |
| --- | --- |
| Word's own files | 62: Arial, Times New Roman, Courier New, Calibri, Cambria, Aptos and its variants, Verdana, Georgia, Tahoma, Trebuchet MS, Garamond, Century, Century Gothic, Book Antiqua, Arial Narrow, Symbol, Wingdings, the MS, Yu, YaHei and SimSun families and others |
| Other copies of the file, or the fonts in Word's PDFs | about 880, mostly Latin; many without kerning or ligatures |
| Heights only | Batang, Dotum, Gulim, Meiryo, DengXian Light, HGPSoeiKakugothicUB |

**Still laid out by the font that's installed:**

- **Equations.** Sizes and gaps come from the math font's `MATH` table and outlines. Without Cambria Math, Libertinus Math's are used.
- **Thai, Indic and other joining scripts**, such as Thai in Angsana New, Browallia New and Cordia New.
- **Some Arabic.** Calibri's letters change with the ones around them, beyond the four forms we keep. Fonts Word doesn't have, such as the Persian B Titr, B Zar, B Lotus, B Nazanin and B Mitra, have no data.
- **Letters missing from Word's font**, where which font Word takes them from isn't measured. Their height varies too.
- **Text watermarks**, which are placed by the ink of their letters.
- **Fonts without any data.** Of names in at least 5 of 613 web documents, only Arial Unicode MS; Helvetica and Times are replaced by Word itself.

## The 11 earlier failures

The validation set of December 2025 is retired. With real Calibri and Cambria the current build passes 107 of its 119 documents, and 108 with substitutes. These are the causes of the 11 failures. Where the exact rule isn't clear yet, it says so.

| Cause | Failures | How common in web documents |
| --- | --- | --- |
| East Asian or Arabic fonts missing, so stand-ins change line heights or widths | 2, and part of a third | East Asian text on a line grid 7%, Arabic script 2% |
| Autofit table with merged cells, rows that start late and pictures (rule unclear) | 1 | autofit with cells merged across 16%, rows that start late 3% |
| Autofit table with a negative indent, which Word lets grow wider by that indent | 1 | autofit with any indent 14% |
| Table indent in a binary DOC applied where Word doesn't | 1 | DOC with a table indent 8% |
| Word replaces a missing font with a different one than Quire, in a header table | 1 | table in a header 6% |
| Page background and art border in a binary DOC | 1 | page background 3%, page border 2% |
| Nested groups of old VML drawings | 1 | grouped objects 3% |
| Bordered text makes a line too tall, and the last line of a page fits differently (rule unclear) | 1 | text border 1% |
| Room for the shadow of in-line WordArt (likely, not confirmed) | 1 | WordArt 1% |
| Freeform shape in a binary DOC not drawn | 1 | freeform shapes in 2% of DOCX |

Tables cause 3 of the 11 and fonts at least 3. Only the bordered-text document has a wrong page count.

**New unseen set:** 145 fresh web documents that Word could print. The current build passes **121 (83%)**, with a mean error of 2.99% and 140 page counts right. The old set had 90%. With sets this small the difference could be chance.

## Ranked list

- **Documents** is the share of web documents using the feature, in total and by format.
- **Measured:** Word was tested on this feature's ordinary use with controlled variations, the results are saved, and the rule we found explains at least 97% of them. This isn't proof of exactness.
- **Partly:** only some values, modes or combinations were measured, or known differences remain.
- **Unknown:** no recorded Word measurement was found.
- Names like `QF26` and `columns-15` are experiments in `quire-corpus/sweep/`, with matching cases. "Tests" are in `crates/*/tests` and quote Word's numbers. `found.md` is `quire-corpus/swarm/found.md`. The suites from `sweep.py` were replayed with build 7957dad. `QD26`, `QI26`, `QV26` and `fontscan.py` results are earlier ones.

| # | Feature | Documents | DOCX | DOC | Status | Word measurements | Still missing |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 1 | paragraph: empty | 97% | 96% | 99% | partly | tests empty_line_mark | fonts and sizes of the mark, inside cells |
| 2 | script: latin | 92% | 94% | 87% | partly | QD26, latin-edge-15 480/480, latin-precision-15 480/480 | line fit known; rounding of each glyph's position is not |
| 3 | paragraph: align left | 92% | 92% | 90% | measured | QD26, latin-edge-15 480/480 |  |
| 4 | paragraph: widow control | 91% | 92% | 89% | measured | QF26 mix 1,260/1,260 held out, columns-15 432/432 |  |
| 5 | text: bold | 90% | 91% | 90% | partly | gen/fontscan.py (920 fonts), kerning-15 480/480 | widths at 10 pt only; synthetic bold |
| 6 | paragraph: line single | 89% | 86% | 95% | partly | QAI26 (modes 14 and 15), tests layout | other modes, rounding of heights |
| 7 | paragraph: align center | 78% | 76% | 84% | partly | QBB26, width-15 358/432 | short plain lines at other sizes; rounding |
| 8 | A4 paper | 72% | 69% | 78% | partly | single probes | nearly all experiments use Letter |
| 9 | paragraph: line multiple | 61% | 71% | 39% | measured | QAI26 1,656/1,656 (modes 14 and 15) | other modes |
| 10 | paragraph: space after | 59% | 69% | 39% | measured | context-gap-15 400/400, running-14 360/360 |  |
| 11 | paragraph: align justify | 55% | 52% | 63% | measured | QN26 1,035/1,035; modes 11 and 14 324/324 | lines mixing fonts and scripts |
| 12 | paragraph: indent left | 52% | 52% | 54% | measured | QBB26 960/960, QAG26 1,392/1,392 |  |
| 13 | any table | 49% | 49% | 50% | partly | see the table rows |  |
| 14 | script: latin accented | 48% | 48% | 50% | partly | gen/fontscan.py: 3,484 of 3,664 faces | line fit and kerning of these letters |
| 15 | compatibility mode 15 | 47% | 69% | – | partly | default of most experiments | see the other rows |
| 16 | any picture | 46% | 50% | 37% | partly | QI26, QK26, QT26 | vector pictures, scaled pixels |
| 17 | text: italic | 42% | 42% | 41% | partly | gen/fontscan.py, kerning-15 480/480 | as bold |
| 18 | table: borders | 36% | 38% | 33% | measured | QE26 432/432 in modes 14 and 15, QAD26 1,296/1,296 | single lines only; other styles in tests |
| 19 | page: footer | 36% | 38% | 31% | partly | running-14 360/360 (mode 14) | mode 15, real fonts and line spacing |
| 20 | paragraph: space before | 36% | 38% | 33% | measured | context-gap-15 400/400, running-14 360/360 |  |
| 21 | any floating object | 36% | 39% | 29% | partly | see the wrap rows |  |
| 22 | table: row height minimum | 35% | 36% | 34% | partly | tests least_heights_and_percent_columns, inner_row_least_height | not varied by itself |
| 23 | paragraph: tab default stops | 34% | 32% | 40% | partly | tests zero_default_tab, tabs_out_of_stops | not varied by itself |
| 24 | table: autofit | 34% | 35% | 31% | partly | QAP26 2,136/2,160, QAS26 2,060/2,160, QE26 narrow 897/960 | uneven rows, pictures, negative indents; 2 of the 11 failures |
| 25 | paragraph: indent first line | 33% | 31% | 37% | partly | list-tabs-15 432/432, pilot-para-15 458/495 | not varied by itself |
| 26 | binary DOC | 32% | 0.0% | 100% | partly | binary-spacing-11 480/480, legacy-mixed-15 264/290, tests doc_* | table widths and indents, page art |
| 27 | paragraph: align right | 32% | 32% | 31% | partly | QBB26, width-15 358/432 | as centred |
| 28 | list: bullet | 32% | 35% | 25% | partly | tests symbol_bullets, label_drawing_fonts | sizes and fonts of the text beside it |
| 29 | script: symbol | 31% | 28% | 36% | partly | math-text-15 480/480, QQ26 360/360, found.md P6 | bullets, arrows, box drawing |
| 30 | table: width set | 31% | 32% | 29% | measured | fixed-15 450/450, QO26 | autofit tables with a set width |
| 31 | text: no break space | 30% | 31% | 29% | partly | tests no_break_space_runs | width when justified |
| 32 | page: header | 30% | 34% | 21% | partly | running-14 360/360 (mode 14) | mode 15, real fonts and line spacing |
| 33 | field: page number | 30% | 30% | 28% | partly | tests unprintable_page_numbers, chapter_page_numbers |  |
| 34 | list: number | 29% | 30% | 28% | measured | list-tabs-15 432/432 (mode 15) | other modes |
| 35 | paragraph: widow control off | 28% | 27% | 30% | measured | QF26 mix 1,260/1,260 held out, footnote-15 480/480 |  |
| 36 | table: width auto | 28% | 27% | 29% | partly | QAB26 1,332/1,332 and 864/864 fixed; QAP26 autofit | autofit cases that fail |
| 37 | text: line break | 28% | 30% | 23% | partly | used in many suites; tests section_end_after_line_break | justified lines, line ends |
| 38 | text: mixed sizes in paragraph | 27% | 26% | 30% | measured | QN26 486/486, QAI26 1,656/1,656 |  |
| 39 | object: inline picture | 26% | 30% | 20% | partly | tests object_only_line, inline_picture_position, inline_picture_twips | beside text of several sizes |
| 40 | table: cell borders | 26% | 25% | 29% | partly | tests contested_cell_borders, table_border_margins | conflicts by width and style |
| 41 | table: fixed widths | 26% | 26% | 28% | measured | fixed-15 450/450, QAB26 1,332/1,332 |  |
| 42 | paragraph: indent right | 26% | 27% | 25% | measured | QD26 368/368 and 184/184 held out, latin-edge-15 |  |
| 43 | table: cell vertical align | 26% | 24% | 29% | partly | QBE26, merged-exact-15 480/480 | ordinary rows of automatic height |
| 44 | Letter paper | 24% | 27% | 18% | measured | default of most experiments |  |
| 45 | object: wrap in front of text | 24% | 25% | 21% | partly | tests page_side_objects, margin_area_anchor, float_page_of_anchor | not varied by itself |
| 46 | paragraph: keep with next | 23% | 21% | 28% | measured | QF26 1,296/1,296, QAU26 500/500 |  |
| 47 | paragraph: indent hanging | 23% | 23% | 23% | measured | list-tabs-15 432/432, QBB26 960/960 |  |
| 48 | page: header object | 23% | 27% | 15% | partly | tests header_table_objects, wrapped_object_in_footer | not varied by itself |
| 49 | table: merged across | 23% | 21% | 26% | partly | QAP26 2,136/2,160, QS26 384/384, QAS26 2,060/2,160 | widths that conflict with the grid |
| 50 | table: indent | 22% | 21% | 24% | partly | tests table_list_indent, normal_table_implicit_indent | autofit and binary DOC; 2 of the 11 failures |
| 51 | text: mixed fonts in paragraph | 20% | 18% | 25% | partly | QAL26, QW26 (markers in another font) | line height of mixed fonts |
| 52 | object: shape | 20% | 22% | 17% | partly | tests layout, arrow_heads, custom_dashes | custom shapes in binary DOC |
| 53 | paragraph: tab left | 20% | 19% | 21% | partly | list-tabs-15 432/432, tests tabs_past_the_indent | plain tabbed text at varied sizes |
| 54 | text: kerning | 20% | 19% | 22% | partly | kerning-15 480/480, QAN26 479/480, found.md P3 | pairs of Candara, Corbel, Palatino, Segoe UI |
| 55 | table: cell margins horizontal | 18% | 18% | 21% | measured | QE26 432/432, QAA26 648/648, cell-spacing-14 400/400 |  |
| 56 | paragraph: indent negative | 17% | 18% | 16% | partly | QAG26, QAK26, tests wrap_negative_indent | away from floating objects |
| 57 | legacy layout options | 17% | 24% | – | partly | tests number_tab_option, balanced_spaces, top_line_height | most switches one by one |
| 58 | paragraph: contextual spacing | 16% | 20% | 7.2% | measured | context-gap-15 400/400 (1,500/1,500 over three modes) |  |
| 59 | text: page break | 16% | 18% | 13% | partly | tests blank_manual_break, opening_break, page_break_mark_fits | varied fonts and spacing |
| 60 | text: superscript | 15% | 16% | 14% | measured | scripts-15 400/400, script-pairs-15 480/480, QAL26 1,169/1,200 | some fonts |
| 61 | object: text box | 15% | 17% | 11% | partly | tests no_wrap_text_box, textbox_shrink, linked_text_boxes | insets and automatic height varied together |
| 62 | paragraph: border | 14% | 16% | 12% | partly | QZ26 384/384 in modes 11, 14 and 15 (page ends) | positions of the lines, joined boxes |
| 63 | paragraph: line exact | 14% | 13% | 15% | measured | QF26, footnote-15 480/480, running-14 360/360 |  |
| 64 | text: half point size | 12% | 12% | 13% | measured | QV26 768/768 sizes | rule known but held back from the code |
| 65 | paragraph: tab right | 12% | 13% | 11% | partly | tests tabs_at_the_edge, center_tab_indent | not varied by itself |
| 66 | table: merged down | 12% | 11% | 14% | partly | QBE26, merged-exact-15 480/480; QAC26 2,614/3,888 | multi-row rule held back (QAC26/full.patch) |
| 67 | list: nested level | 12% | 12% | 12% | partly | tests legal_numbering, one_style_per_list_level |  |
| 68 | page: several sections | 11% | 13% | 8.2% | partly | tests continuous_section_pages, section_restart_parity |  |
| 69 | page: different first header | 11% | 12% | 9.2% | partly | single probes | no systematic check |
| 70 | table: centered or right | 11% | 12% | 8.9% | partly | QAA26, tests wide_table_alignment | autofit tables |
| 71 | text: spacing condensed | 11% | 12% | 8.9% | partly | QAM26 344/384 held out, width-15 358/432, tests condensed_advances | rounding of each letter |
| 72 | compatibility mode 14 | 11% | 16% | – | partly | cell-spacing-14, running-14, split-rows-14, QAK26 | autofit, floating objects, justification |
| 73 | object: wrap behind text | 11% | 13% | 5.5% | partly | single probes | not varied by itself |
| 74 | script: cyrillic | 10% | 8.0% | 15% | partly | greek-cyrillic-15 479/480, QX26 896/896 | line fit, kerning, other fonts |
| 75 | paragraph: tab center | 9.9% | 11% | 8.2% | partly | tests center_tab_indent, spaces_before_next_tab | not varied by itself |
| 76 | page: number restart | 9.9% | 12% | 4.8% | partly | tests section_restart_parity |  |
| 77 | paragraph: space auto | 9.7% | 10% | 8.9% | partly | tests auto_space_in_lists, added_space_after_break |  |
| 78 | list: letters or roman | 9.4% | 9.8% | 8.5% | partly | list-tabs-15 (decimal labels only) | widths of other labels |
| 79 | paragraph: keep lines | 9.2% | 12% | 4.1% | measured | QAU26 500/500, footnote-15 480/480, columns-15 432/432 |  |
| 80 | paragraph: line at least | 9.2% | 7.8% | 12% | partly | tests layout, least_heights_and_percent_columns | not varied by itself |
| 81 | object: wrap square | 8.4% | 9.5% | 6.1% | measured | square-wrap-15 450/450, QAG26 1,392/1,392, QAK26 3,088/3,088 |  |
| 82 | text: spacing expanded | 7.9% | 8.2% | 7.5% | partly | QAM26 344/384 held out, width-15 358/432 | as condensed |
| 83 | script: east asian punctuation | 7.8% | 5.7% | 12% | partly | cjk-brackets-15 384/384, tests cjk_quote_break | punctuation squeezed at line ends |
| 84 | table: floating | 7.7% | 8.2% | 6.8% | partly | tests floating_table_* (8 tests) | not varied systematically |
| 85 | script: chinese characters | 7.7% | 5.7% | 12% | partly | tests missing_east_asian_fonts, east_asian_lines | real fonts, grid pages; 2 of the 11 failures |
| 86 | table: row not split | 7.3% | 5.9% | 10% | partly | QAU26 500/500, tests cells_and_rows_that_stay_whole | pilot-page-15 321/500 |
| 87 | page: line grid | 7.2% | 5.5% | 11% | partly | tests layout, footnotes_over_pages, space_in_lines | fonts taller than a grid line |
| 88 | field: page count | 7.1% | 8.2% | 4.8% | partly | tests field_result_formatting |  |
| 89 | table: width percent | 7.1% | 7.8% | 5.5% | measured | QO26 2,950/2,952 | autofit tables |
| 90 | paragraph: indent in characters | 6.7% | 4.6% | 11% | **unknown** | probes only, no recorded result |  |
| 91 | table: cell own margins | 6.4% | 7.0% | 5.1% | partly | merged-exact-15, QAT26 | ordinary rows |
| 92 | text: all caps | 6.4% | 5.7% | 7.8% | partly | QAN26 caps 130/144 |  |
| 93 | text: east asian latin gap | 6.3% | 4.6% | 9.9% | partly | tests script_gaps | with justification |
| 94 | object: picture crop | 6.2% | 7.7% | 3.1% | measured | QI26 507/507 |  |
| 95 | object: metafile | 6.2% | 5.5% | 7.5% | partly | tests doc_object_pictures (DOC only), quire-pdf metafile | WMF; EMF with shapes, wide pens, hatches or EMF+ drawing stay one picture |
| 96 | text: symbol font | 6.2% | 5.2% | 8.2% | partly | tests symbol_glyph_ink, symbol_letters | the glyphs themselves |
| 97 | page: landscape | 6.1% | 5.9% | 6.5% | partly | running-14 and split rows use a landscape sheet | header and paper changes |
| 98 | page: header table | 5.8% | 7.0% | 3.4% | partly | tests header_table_objects |  |
| 99 | paragraph: frame | 5.5% | 3.1% | 11% | partly | tests frame_* (6 tests), text_frame_attributes | not varied systematically |
| 100 | text: opentype features | 5.5% | 8.2% | 0.0% | partly | tests ligatures_and_squeezed_spaces, kerned_aptos | other fonts and number forms |
| 101 | table: no wrap | 5.5% | 6.2% | 4.1% | partly | QAP26, tests cells_and_rows_that_stay_whole |  |
| 102 | page: continuous section | 5.4% | 6.0% | 4.1% | partly | tests continuous_section_pages, continuous_section_margins |  |
| 103 | VML drawing | 5.2% | 7.7% | – | partly | tests vml_*, inline_vml_room | nested groups; 1 of the 11 failures |
| 104 | compatibility mode 12 | 4.9% | 7.2% | – | partly | single probes, no suite | differences from 11 and 14 |
| 105 | table: cell margins vertical | 4.7% | 4.6% | 5.1% | measured | QAO26 2,620/2,620, QAT26 3,620/3,620 (exact rows) | automatic rows only in tests |
| 106 | no compatibility mode stated | 4.6% | 6.9% | – | partly | single probes, no suite | differences from 11 and 12 |
| 107 | paragraph: auto hyphenation | 4.3% | 5.1% | 2.7% | partly | tests hyphenated_languages, word_hyphens | languages other than English |
| 108 | note: footnote | 4.3% | 4.7% | 3.4% | measured | footnote-15 480/480 | notes split over pages only in tests |
| 109 | object: wrap tight | 4.2% | 4.7% | 3.1% | partly | tests tight_wrap_lines, anchors_below_tight_objects; about 3,000 probes | not gathered into one rule |
| 110 | list: multilevel number | 4.0% | 4.2% | 3.4% | partly | list-tabs-15, tests legal_numbering |  |
| 111 | field: form | 3.8% | 3.8% | 3.8% | partly | tests checkbox_line_height, spaces_in_field_results |  |
| 112 | table: row height exact | 3.6% | 3.6% | 3.8% | measured | QAO26 2,620/2,620, QAT26 3,620/3,620, QAX26 5,704/5,752 |  |
| 113 | page: columns | 3.5% | 3.8% | 3.1% | measured | columns-15 432/432, QF26 1,260/1,260 held out | balancing only in tests |
| 114 | page: other size | 3.4% | 3.6% | 3.1% | measured | running-14 360/360, QF26, columns-15 |  |
| 115 | table: uneven rows | 3.3% | 3.1% | 3.8% | partly | tests table_cell_edges, 10 probes | with autofit; 1 of the 11 failures |
| 116 | field: other | 3.2% | 2.6% | 4.4% | **unknown** | none found |  |
| 117 | paragraph: tab leader | 3.2% | 2.8% | 4.1% | partly | tests tabs_at_the_edge | spacing of the dots |
| 118 | object: group | 3.2% | 3.6% | 2.4% | partly | tests vml_group_autofit, doc_grouped_pictures | nested groups; 1 of the 11 failures |
| 119 | text: small caps | 3.0% | 2.8% | 3.4% | partly | tests small_capitals | languages with their own rules |
| 120 | object: wrap top and bottom | 2.9% | 3.3% | 2.0% | partly | 438 probes | not gathered into one rule |
| 121 | table: header row | 2.9% | 2.9% | 2.7% | measured | QAU26 500/500 |  |
| 122 | text: soft hyphen | 2.8% | 2.3% | 3.8% | partly | tests layout, arabic_soft_hyphens |  |
| 123 | text: scaled width | 2.6% | 3.3% | 1.4% | partly | QP26 3,984/3,984 wraps, QV26 1,224/1,224 | position of each letter: width-15 358/432 |
| 124 | table: nested | 2.5% | 2.8% | 2.0% | partly | tests nested_table_legacy_indent, cell_end_after_nested_table |  |
| 125 | field: cross reference | 2.5% | 2.4% | 2.7% | partly | tests ref_refreshed, pageref_over_paragraphs |  |
| 126 | text: subscript | 2.4% | 2.1% | 3.1% | measured | scripts-15 400/400, script-pairs-15 480/480 |  |
| 127 | object: embedded | 2.4% | 1.5% | 4.4% | partly | tests ole_paragraph_mark, ole_print_preview |  |
| 128 | script: japanese kana | 2.4% | 2.1% | 3.1% | partly | tests proportional_japanese, vertical_japanese | real fonts |
| 129 | paragraph: right to left | 2.3% | 2.3% | 2.4% | partly | rtl-decimal-15 432/432, tests bidi_* |  |
| 130 | field: contents table | 2.1% | 1.8% | 2.7% | partly | tests toc_link_style, pageref_over_paragraphs |  |
| 131 | page: different odd even header | 2.0% | 2.0% | 2.0% | partly | tests even_page_headers |  |
| 132 | page: border | 2.0% | 2.4% | 1.0% | partly | tests page_border_text_offset, star_page_border, balloon_page_border | art borders; 1 of the 11 failures |
| 133 | text: right to left run | 2.0% | 2.0% | 2.0% | partly | rtl-decimal-15 432/432, tests bidi_order |  |
| 134 | script: private | 2.0% | 1.5% | 3.1% | partly | tests private_use_boxes |  |
| 135 | table: style text formatting | 1.9% | 2.6% | 0.3% | partly | tests table_style_* (5 tests) |  |
| 136 | script: arabic | 1.9% | 2.0% | 1.7% | partly | tests arabic_kerning, traditional_arabic, kashida_justification | real fonts; 1 of the 11 failures |
| 137 | list: label right or centered | 1.9% | 1.6% | 2.4% | partly | list-tabs-15 432/432 |  |
| 138 | page: mixed orientation | 1.9% | 2.3% | 1.0% | **unknown** | probes only, no recorded result |  |
| 139 | text: raised or lowered | 1.8% | 1.8% | 1.7% | partly | QAI26, binary-spacing-11, tests position_* | modes 14 and 15 together |
| 140 | paragraph: text alignment | 1.8% | 2.1% | 1.0% | partly | tests space_in_lines, aligned_position |  |
| 141 | page: unequal columns | 1.7% | 1.8% | 1.4% | partly | tests balanced_unlike_columns |  |
| 142 | list: space or no suffix | 1.7% | 1.1% | 2.7% | measured | list-tabs-15 432/432 |  |
| 143 | paragraph: align other | 1.5% | 1.1% | 2.4% | partly | tests kashida_justification, layout | Thai |
| 144 | object: rotated | 1.5% | 1.8% | 1.0% | partly | QK26 (7 angles), tests turned_picture_room |  |
| 145 | script: greek | 1.4% | 1.3% | 1.7% | partly | greek-cyrillic-15 479/480, QW26 391/400 held out | other fonts |
| 146 | table: rotated text | 1.4% | 1.3% | 1.7% | measured | QAX26 5,704/5,752 (exact rows) | automatic rows only in tests |
| 147 | list: no label | 1.4% | 0.7% | 3.1% | partly | tests undefined_level_tab, numbered_blank_lines |  |
| 148 | table: right to left | 1.3% | 1.5% | 1.0% | partly | tests rtl_tables, bidi_decimal_tab |  |
| 149 | text: column break | 1.3% | 1.8% | 0.3% | measured | QF26 1,296/1,296, columns-15 432/432 |  |
| 150 | font: embedded | 1.3% | 1.6% | 0.7% | partly | tests embedded_font_names, installed_font_beats_embedded |  |
| 151 | object: horizontal rule | 1.2% | 1.5% | 0.7% | partly | tests horizontal_rules |  |
| 152 | page: right to left | 1.2% | 1.0% | 1.7% | partly | tests rtl_gutter |  |
| 153 | paragraph: tab aligned | 1.2% | 1.8% | 0.0% | **unknown** | none found | test exists without Word's numbers |
| 154 | list: other format | 1.1% | 0.7% | 2.0% | partly | tests east_asian_labels_and_tabs |  |
| 155 | paragraph: page break before | 1.1% | 0.8% | 1.7% | partly | QF26, tests keep_next_chains |  |
| 156 | compatibility mode 11 | 0.8% | 1.1% | – | partly | binary-spacing-11, split-rows-11, QAK26, QZ26 | autofit, justification |
