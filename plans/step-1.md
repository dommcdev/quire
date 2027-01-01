# Step 1: Define

Every area of Word that affects how a page looks.

**Done when** every area has its full list of settings, values and extremes, every item in Microsoft's file format is assigned to an area or marked "doesn't change the page", and Dominic agrees.

## To do

- [x] Draft the areas
- [x] Assign every element, attribute and value of Microsoft's file format to an area: 9,211 items, none left (`tools/scope.py`). 1,761 are marked as not changing the page, each with a reason.
- [x] Add what no file contains, such as how Word breaks lines, replaces fonts and rounds
- [ ] Write each area's entry: 70 of 74
- [x] Check the list against what 2,721 real documents contain
- [ ] Check the list against Word's own menus and dialogs
- [ ] Have someone who wrote none of it look for gaps
- [ ] Put the areas in order: what others depend on first, then the most common
- [ ] Dominic agrees

## What an entry looks like

> **Paragraph borders** · 14% of documents
> **Settings:** side, line style, width, distance, colour, shadow, with every value listed
> **Works together with:** indents, line spacing, identical neighbours, page ends, tables
> **Extremes:** box taller than a page, widest line, no line

## Areas

Percentages are shares of 906 documents from the web, counted in December 2026. "–" means not counted.

| # | Area | Documents |
| --- | --- | --- |
| | **Basics** | |
| 1 | [Units and rounding](areas/01-units-and-rounding.md) | all |
| 2 | [Compatibility modes 15, 14, 12, 11 and none](areas/02-compatibility-modes.md) | 15: 47%, 14: 11%, 12: 5%, none: 5%, 11: 1% |
| 3 | [Layout options for old versions](areas/03-layout-options.md) | 17% |
| 4 | [Font measurements: widths, line heights](areas/04-font-measurements.md) | all |
| 5 | [Missing and embedded fonts](areas/05-fonts.md) | embedded 1% |
| | **Text** | |
| 6 | [Letter positions, kerning, ligatures and other font features](areas/06-letter-positions.md) | kerning 20%, features 6% |
| 7 | [Sizes, bold, italic](areas/07-size-bold-italic.md) | bold 90%, italic 42% |
| 8 | [Superscript, subscript, raised and lowered text](areas/08-superscript-and-raised.md) | 15%, 2%, 2% |
| 9 | [All caps and small caps](areas/09-capitals.md) | 6%, 3% |
| 10 | [Letter spacing and scaled width](areas/10-letter-spacing.md) | condensed 11%, expanded 8%, scaled 3% |
| 11 | [Underline, strikethrough, highlight, colour](areas/11-lines-and-colour.md) | underline 50%, colour 50% |
| 12 | [Text borders and shading](areas/12-text-borders.md) | borders 1% |
| 13 | [Text effects: shadow, outline, glow, fills](areas/13-text-effects.md) | – |
| 14 | [Symbols, special characters and hidden text](areas/14-symbols.md) | symbols 31%, no-break spaces 30% |
| | **Paragraphs** | |
| 15 | [Line breaks](areas/15-line-breaks.md) | all |
| 16 | [Hyphenation](areas/16-hyphenation.md) | 4%, soft hyphens 3% |
| 17 | [Alignment](areas/17-alignment.md) | centred 78%, justified 55%, right 32% |
| 18 | [Indents](areas/18-indents.md) | left 52%, first line 33%, right 26%, hanging 23% |
| 19 | [Tabs and leaders](areas/19-tabs.md) | left 20%, right 12%, centre 10%, leaders 3% |
| 20 | [Line spacing](areas/20-line-spacing.md) | single 89%, multiple 61%, exact 14%, at least 9% |
| 21 | [Space before and after](areas/21-space-before-after.md) | after 59%, before 36% |
| 22 | [Paragraph borders and shading](areas/22-paragraph-borders.md) | borders 14% |
| 23 | [Page-break rules: widows, keep together, keep with next](areas/23-page-breaks.md) | widows 91%, next 23%, lines 9% |
| 24 | [Frames and drop caps](areas/24-frames-and-drop-caps.md) | 6% |
| | **Styles and lists** | |
| 25 | [Styles, defaults and themes](areas/25-styles-and-themes.md) | – |
| 26 | [Bullets](areas/26-bullets.md) | 32% |
| 27 | [Numbering and multilevel lists](areas/27-numbering.md) | 29% |
| | **Tables** (49%) | |
| 28 | [Table and column widths, indent, alignment](areas/28-table-widths.md) | autofit 34%, fixed 26% |
| 29 | [Row heights](areas/29-row-heights.md) | at least 35%, exact 4% |
| 30 | [Cell margins and vertical alignment](areas/30-cell-margins.md) | 18%, 26% |
| 31 | [Merged cells and uneven rows](areas/31-merged-cells.md) | across 23%, down 12%, uneven 3% |
| 32 | [Borders and where they join](areas/32-table-borders.md) | 36% |
| 33 | [Cell shading](areas/33-cell-shading.md) | – |
| 34 | [Table styles](areas/34-table-styles.md) | 2% format text |
| 35 | [Tables across pages: split rows, repeated headers](areas/35-tables-across-pages.md) | not split 7%, headers 3% |
| 36 | [Nested tables](areas/36-nested-tables.md) | 3% |
| 37 | [Floating tables](areas/37-floating-tables.md) | 8% |
| 38 | [Turned text in cells](areas/38-turned-text.md) | 1% |
| | **Pages** | |
| 39 | [Paper and margins](areas/39-paper-margins.md) | A4 72%, Letter 24%, landscape 6% |
| 40 | [Sections and breaks](areas/40-sections-breaks.md) | 11%, page breaks 16% |
| 41 | [Headers and footers](areas/41-headers-footers.md) | footers 36%, headers 30% |
| 42 | [Columns](areas/42-columns.md) | 4% |
| 43 | [Page borders and background](areas/43-page-borders-background.md) | 2%, 3% |
| 44 | [Line numbers](areas/44-line-numbers.md) | – |
| 45 | [Line grid](areas/45-line-grid.md) | 7% |
| 46 | [Vertical alignment of a page](areas/46-page-vertical-alignment.md) | – |
| 47 | [Footnotes and endnotes](areas/47-notes.md) | footnotes 4% |
| | **Pictures and shapes** (any picture 46%, any floating object 36%) | |
| 48 | [Inline pictures](areas/48-inline-pictures.md) | 26% |
| 49 | [Position and layers of floating objects](areas/49-floating-position.md) | in front 24%, behind 11% |
| 50 | [Text wrapping](areas/50-text-wrapping.md) | square 8%, tight 4%, top and bottom 3% |
| 51 | [Crop, rotate, recolour](areas/51-crop-rotate-recolour.md) | crop 6%, rotate 2% |
| 52 | [Picture formats and compression](areas/52-picture-formats.md) | PNG 29%, JPEG 21%, EMF and WMF 6% |
| 53 | [Shapes, lines and arrows](areas/53-shapes-lines-arrows.md) | 20% |
| 54 | [Fills and effects of shapes](areas/54-fills-effects.md) | – |
| 55 | [Text boxes](areas/55-text-boxes.md) | 15% |
| 56 | [Groups](areas/56-groups-canvases.md) | 3% |
| 57 | [Old drawings (VML), WordArt and watermarks](areas/57-vml-wordart-watermarks.md) | VML 5%, WordArt 1% |
| | **Fields and review** | |
| 58 | [Page numbers, dates and other fields](areas/58-page-numbers-dates-fields.md) | page numbers 30%, page count 7% |
| 59 | [Contents, cross-references, captions, indexes](areas/59-contents-references-captions-indexes.md) | contents 2%, references 3% |
| 60 | [Form fields and content controls](areas/60-forms-content-controls.md) | form fields 4% |
| 61 | [Tracked changes and comments](areas/61-tracked-changes-comments.md) | – |
| | **Other scripts** | |
| 62 | [Cyrillic and Greek](areas/62-cyrillic-and-greek.md) | 10%, 1% |
| 63 | [Chinese, Japanese and Korean](areas/63-cjk.md) | Chinese characters 8%, kana 2% |
| 64 | [Arabic and Hebrew](areas/64-arabic-and-hebrew.md) | right-to-left 2% |
| 65 | [Thai, Indic and others](areas/65-thai-indic-others.md) | – |
| | **Special objects** | |
| 66 | [Equations](areas/66-equations.md) | – |
| 67 | [Charts](areas/67-charts.md) | – |
| 68 | [SmartArt](areas/68-smartart.md) | – |
| 69 | [Embedded objects, 3-D models and ink](areas/69-embedded-objects.md) | embedded 2% |
| | **Files** | |
| 70 | [Old `.doc` files](areas/70-old-doc-files.md) | 32% |
| 71 | Imported content: other files and web pages inside a document | – |
| | **Shared by many areas** | |
| 72 | Colours: theme, tint, shade, conversion | – |
| 73 | Text inside shapes, charts and SmartArt | – |
| 74 | Word's own options for printing and viewing | all |
