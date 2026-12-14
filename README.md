# Quire

A fast, minimal, native word processor with Google Docs' look and feel, for local files: DOCX,
ODT and legacy DOC. Written in Rust on [Rune](https://github.com/anomalyco/rune) (GPU-rendered,
native Wayland), with its own Word-compatible layout engine.

Install the latest build (no Rust needed; any x86_64 Linux with glibc 2.28+, i.e. anything
from 2018 on):

```sh
curl -fsSL https://raw.githubusercontent.com/dommcdev/quire/main/install.sh | sh
# … | QUIRE_DEFAULT=1 sh   also makes it the default app for .docx/.odt/.doc
```

CI publishes a `nightly` build of every push to `main` (and a release per `v*` tag), after
smoke-testing it on Rocky 8, Debian 11, Ubuntu 22.04 and openSUSE Tumbleweed.

Or build it yourself:

```sh
cargo run --release -p quire -- path/to/file.docx
packaging/install.sh            # build + install to ~/.local (add --default to own .docx/.odt/.doc)
```

## What it does

Google Docs' editor, minus the cloud:

- **Chrome:** title with the file's format and save state,
  File/Edit/View/Insert/Format/Tools/Help menus with icons, the pill toolbar (undo/redo, print,
  spell check, paint format, find, zoom, paragraph style, font, size −/+, bold/italic/underline,
  text and highlight colour, link, comment, image, table grid, align, line spacing, checklist,
  bullet and numbering styles, indent, clear formatting) that folds into an overflow menu in
  narrow windows, compact mode (Ctrl+Shift+F), closable document outline, an interactive ruler
  (drag indents and margins), find bar with highlighted matches, right-click menu, optional word
  count, non-printing characters.
- **Text:** fonts, sizes, bold/italic/underline/strikethrough, super/subscript, colours,
  highlight, capitalization, links (Ctrl+click follows; the Link dialog suggests the document's
  headings and bookmarks), bookmarks (Insert > Bookmark, flagged in the margin), clear
  formatting.
- **Paragraphs:** Normal text, Title, Subtitle, Heading 1–6; alignment; line spacing; space
  before/after; indents; bulleted, numbered and checklists with Google Docs' autoformat (`* `,
  `1. `, `[] `, `# `), restart or continue numbering; tabs and tab stops; borders and shading
  (sides, width, solid/dotted/dashed, colour, background, padding), with consecutive bordered
  paragraphs joined into one box as Word draws them.
- **Structure:** tables (insert from a grid, rows/columns, merge/unmerge cells, cell colour,
  drag column borders, delete; pin header rows (repeated on each page), distribute columns, sort
  A→Z / Z→A by the caret's column; Table properties for column width, minimum row height, cell
  padding, border width and colour, cell vertical alignment, table alignment and indent; Word
  table styles with header rows, banding and first/last row/column formats; floating tables with
  text wrapped around them), page and section breaks, columns, headers and footers (different
  first page, different odd & even, header and footer margins) with page numbers, footnotes,
  table of contents, special characters.
- **Images:** inline and floating (in line, wrap text on both sides / left / right / largest,
  break text, behind or in front of text) with text wrapping around them on both sides when placed
  mid-column; select, drag the handles to resize, drag floating ones to move; crop (double-click,
  or the crop button: drag the black handles; Enter when done; Reset crop); Image options
  (recolour: greyscale, washout, sepia, blue; transparency, brightness, contrast), with Word's
  picture adjustments shown and saved (including duotone in both DOCX and ODT); alt text; paste
  images. PNG, JPEG, GIF, WebP, BMP, SVG, and WMF/EMF (converted to vector drawings), from DOCX,
  ODT and legacy DOC (OfficeArt pictures).
- **Shapes and text boxes:** DrawingML shapes, groups and text boxes are drawn (preset and
  custom geometry including callouts and clouds, theme colours, outlines, text turned with its
  shape, vertical and unwrapped text boxes), can be inserted (Insert > Text box) or edited by
  double-clicking them, and save back to DOCX preserving shape styling. Watermarks (Word's VML
  ones and plain WordArt) are drawn stretched and turned as Word draws them, and curved/envelope
  WordArt presets (arches, circles, buttons, rings, waves, triangles, chevrons, inflations, fades,
  slants, cascades, cans) are laid out letter by letter along their curve or envelope; Insert >
  Watermark adds, changes or removes a text watermark (diagonal or horizontal, colour,
  transparency) that Word and LibreOffice show too.
- **Charts:** column, bar, line, area, pie, doughnut, scatter, bubble, radar and stock
  (high–low–close) charts (3D ones drawn flat, column-and-line combinations with a secondary
  axis when they have one) drawn from the data cached in the document (titles, legends, axes,
  gridlines, data labels, point colours), on screen and in PDF; the chart itself is saved as it
  was. SmartArt diagrams are drawn from the drawing Word saves with them (shapes, colours, text)
  and kept as they were.
- **Equations:** Word (OMML) equations laid out as math: fractions, scripts, radicals, sums and
  integrals with limits, growing brackets, functions, accents, matrices and equation arrays.
  Insert > Equation (or Edit equation on one) takes LaTeX-like input: x^2, \frac{a}{b},
  \sqrt{x}, \sum_{i=1}^{n}, \left( … \right), \begin{pmatrix} … \end{pmatrix}, cases, Greek
  letters and symbols.
- **Comments:** highlighted in the text with cards beside the page; add (Ctrl+Alt+M), reply,
  edit, resolve and delete; threads and resolved state round-trip with Word.
- **Suggesting mode:** tracked changes from Word are kept and shown in each author's colour
  (insertions underlined, deletions struck through); switch to suggesting (Ctrl+Alt+Shift+X or
  the mode menu) to make your own; accept or reject each from its card beside the page, or all
  at once (Tools > Review suggested edits). Saved back to DOCX as Word revisions and to ODT as
  tracked changes LibreOffice shows.
- **Page setup:** paper sizes (Letter, Legal, A4, A3, A5, …), portrait/landscape, margins, page
  colour.
- **Tools:** find and replace (match case, regular expressions with $1 groups in replacements),
  word count, spell check with suggestions (system Hunspell dictionaries; on Arch `pacman -S
  hunspell-en_us`), smart quotes, automatic lists, paint format.
- **Files:** open DOCX/ODT/DOC/Markdown/HTML/text, recent documents; version history (a copy
  kept on every save, newest 50: restore or open a copy, Ctrl+Alt+Shift+H); save DOCX/ODT;
  download PDF/TXT/MD/HTML; print dialog (CUPS printers via `lpr`, page ranges, copies,
  two-sided, Save as PDF, or open in PDF viewer); rich copy/paste with other apps (HTML), paste
  from Google Docs and browsers; drag a file onto the window to open it (or an image to insert
  it). DOC files are imported and saved as DOCX, as Google Docs does.

## Fidelity

Layout follows Word's rules, from a study of how ONLYOFFICE emulates Word
([docs/research](docs/research)):

- Line height is Word's: the OS/2 Windows ascent/descent (typo metrics when `USE_TYPO_METRICS`),
  or hhea ascent + descent + line gap if larger, the extra above the text. Calibri 11 = 13.43 pt,
  Times New Roman 12 = 13.8 pt, Arial 11 = 12.65 pt (tested).
- Multiple spacing adds below the line, at-least above; exact trims descent first.
- The gap between paragraphs is `max(after, before)`; contextual spacing; space before is dropped
  at the top of a page that text flowed onto.
- Keep with next, keep lines together, widow/orphan control, page break before.
- Columns with balancing before continuous section breaks, headers/footers that push the body,
  footnotes at the page bottom.
- Fonts documents name but you don't have are swapped for metric-compatible ones so lines break
  where Word breaks them. Carlito (Calibri) and Caladea (Cambria) are bundled (SIL OFL).

DOCX round trip is lossless for what Quire doesn't model: every part it doesn't regenerate
(themes, settings, custom XML, charts, embedded objects) is copied back verbatim, unmodelled
properties are kept and re-emitted in schema order, and untouched styles, list definitions and
images are written back from their original XML. ODT is read and written natively (not via
DOCX).

## Speed

Paragraphs are shaped once (Parley) and cached by revision. An edit reshapes only the paragraph
it touched, and pagination over cached lines is a millisecond or two. Pages are virtualized.
Measured headless on the optimized build, typing into a 59-page document with 142 tables: 3.0 ms
per frame median, 3.9 ms p95. A 30-page DOCX opens in ~25 ms and lays out in ~25 ms.

## Layout of the code

| Crate | What |
|---|---|
| `crates/quire-model` | Document tree (DOCX-shaped: twips, half-points, EMUs), styles and their cascade, lists, editing primitives, the editing session with undo |
| `crates/quire-layout` | Fonts and substitution, shaping, line breaking, pagination, tables, display list, hit testing |
| `crates/quire-formats` | DOCX read/write, ODT read/write, DOC read, HTML and Markdown |
| `crates/quire-pdf` | PDF export from the same display list the screen draws (krilla, embedded subset fonts) |
| `crates/quire-cli` | `quire-cli info FILE…`, `convert IN OUT`, `text FILE`, `pdf IN OUT.pdf`, `fixtures DIR`, `compat DIR` |
| `app` | The Rune app: chrome, canvas, keys, commands |

Every Rune app runs headless for checks: `cargo build --release -p quire --features tooling`, then
`target/release/quire --snap out.png --settle -- file.docx` or `--script events.json`.

For DOCX visual compatibility testing against Microsoft Word (see `tests/compat/README.md`):
`quire-cli fixtures tests/compat` generates standard layout fixtures, `tools/word-render.ps1`
renders `.word.pdf` ground truth from Word, and `quire-cli compat tests/compat` checks 0%
round-trip pixel diff and pixel-diffs every page against Word (or `--lo` for LibreOffice).

## Not yet

Editing chart data (charts are drawn and kept), direct on-canvas inline editing inside text boxes
(double-clicking opens the shape text editor), and tracked formatting changes (`w:rPrChange` /
`w:pPrChange`). See `todo.txt` for the full roadmap.
