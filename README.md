# Quire

A fast, minimal, native word processor with Google Docs' look and feel, for local files: DOCX,
ODT and legacy DOC. Written in Rust on [Rune](https://github.com/anomalyco/rune) (GPU-rendered,
native Wayland), with its own Word-compatible layout engine.

Install the latest build (no Rust needed; any x86_64 Linux with glibc 2.28+, i.e. anything
from 2018 on):

```sh
curl -fsSL https://raw.githubusercontent.com/dommcdev/quire/main/install.sh | sh
```

To also make it the default app for .docx/.odt/.doc, pipe into `QUIRE_DEFAULT=1 sh` instead:

```sh
curl -fsSL https://raw.githubusercontent.com/dommcdev/quire/main/install.sh | QUIRE_DEFAULT=1 sh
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
  formatting; the full Docs palette plus custom hex colours; Insert > Emoji.
- **Paragraphs:** Normal text, Title, Subtitle, Heading 1–6; alignment; line spacing; space
  before/after; keep with next, keep lines together, prevent single lines; indents; bulleted, numbered and checklists with Google Docs' autoformat (`* `,
  `1. `, `[] `, `# `), restart or continue numbering; tabs and tab stops; borders and shading
  (sides, width, solid/dotted/dashed, colour, background, padding), with consecutive bordered
  paragraphs joined into one box as Word draws them.
- **Structure:** tables (insert from a grid, rows/columns, merge/unmerge cells, cell colour,
  drag column borders, split cell, delete; pin header rows (repeated on each page), distribute columns, sort
  A→Z / Z→A by the caret's column; Table properties for column width, minimum row height, cell
  padding, border width and colour, cell vertical alignment, table alignment and indent; Word
  table styles with header rows, banding and first/last row/column formats; floating tables with
  text wrapped around them), page and section breaks, columns, headers and footers (different
  first page, different odd & even, header and footer margins) with page numbers (show on first page, start at), footnotes,
  table of contents, special characters.
- **Images:** inline and floating (in line, wrap text on both sides / left / right / largest,
  break text, behind or in front of text) with text wrapping around them on both sides when placed
  mid-column; select, drag the handles to resize, drag floating ones to move; crop (double-click,
  or the crop button: drag the black handles; Enter when done; Reset crop); Image options
  (recolour: greyscale, washout, sepia, blue; transparency, brightness, contrast), with Word's
  picture adjustments shown and saved (including duotone in both DOCX and ODT); alt text; replace
  image; paste images. PNG, JPEG, GIF, WebP, BMP, SVG, and WMF/EMF (converted to vector drawings), from DOCX,
  ODT and legacy DOC (OfficeArt pictures).
- **Shapes and text boxes:** DrawingML shapes, groups and text boxes are drawn (preset and
  custom geometry including callouts, stars, arrows, flowcharts, braces, connectors and clouds,
  linear gradients, dashed outlines, arrow heads, drop shadows, theme colours, text turned with its
  shape, vertical and unwrapped text boxes). Insert via Insert > Text box or Insert > Drawing; click
  any shape to select, drag its 8 handles to resize, drag floating shapes to move, switch wrapping
  or fill colour from its floating bar, or double-click to edit text directly inline on the page —
  patching OOXML geometry and text in place for lossless DOCX round-trip. Watermarks (Word's VML
  ones and plain WordArt) are drawn stretched and turned as Word draws them, and curved/envelope
  WordArt presets (arches, circles, buttons, rings, waves, triangles, chevrons, inflations, fades,
  slants, cascades, cans) are laid out letter by letter along their curve or envelope; Insert >
  Watermark adds, changes or removes a text watermark (diagonal or horizontal, colour,
  transparency) that Word and LibreOffice show too.
- **Charts:** column, bar, line, area, pie, doughnut, scatter, bubble, radar and stock
  (high–low–close) charts (including stacked/100%-stacked, log axes, Excel axis number formats,
  trendlines, error bars, and column-and-line combos with secondary axes) drawn from cached OOXML
  data on screen and in PDF. Insert charts via Insert > Chart, or double-click any chart to edit its
  type, title, categories, series names and values in-app (updating both rendered parts and the
  cached `word/charts/chartN.xml` on DOCX save). SmartArt diagrams are drawn from the drawing Word
  saves with them (shapes, colours, text) and kept as they were.
- **Equations:** Word (OMML) equations laid out as math: fractions, scripts, radicals, sums and
  integrals with limits, vector stretchy fences, phantoms, border boxes, functions, accents,
  matrices and `&`-aligned equation arrays. Insert > Equation (or Edit equation on one) pairs a
  clickable Structures / Greek / Operators palette with LaTeX-like input (`x^2`, `\frac{a}{b}`,
  `\sqrt{x}`, `\sum_{i=1}^{n}`, `\left( … \right)`, `\begin{pmatrix} … \end{pmatrix}`, `cases`).
- **Comments:** highlighted in the text with cards beside the page; add (Ctrl+Alt+M), reply,
  edit, resolve and delete; threads and resolved state round-trip with Word.
- **Suggesting mode & Compare:** tracked insertions, deletions, and formatting changes
  (`w:rPrChange` / `w:pPrChange`) from Word are kept and shown in each author's colour; switch to
  suggesting (Ctrl+Alt+Shift+X or the mode menu) to make your own; accept or reject each from its
  card beside the page (restoring prior formatting on reject), or all at once (Tools > Review
  suggested edits). Tools > Compare documents (and `quire-cli compare`) diffs two DOCX/ODT files
  into native tracked changes. Saved back to DOCX as Word revisions and to ODT as tracked changes.
- **Page setup:** paper sizes (Letter, Legal, A4, A3, A5, …), portrait/landscape, margins, mirror
  margins & gutter (left/top), page borders, page colour, columns with separator lines, line
  numbers, drop caps, and Google Docs–style Pageless mode (View > Show print layout).
- **Tools:** find and replace (match case, regular expressions with $1 groups in replacements),
  word count, spelling and grammar checking as Docs shows it (red underlines for spelling, blue
  for grammar, right-click suggestions, a personal dictionary kept across sessions): US English
  is built in (SCOWL's Hunspell dictionary; other languages' Hunspell dictionaries are picked up
  from the system), grammar is [Harper](https://github.com/Automattic/harper), checked off the
  UI thread so typing never waits, Tools > Preferences (smart
  quotes, auto-capitalize, automatic lists, custom substitutions, author name), paint format,
  inline link preview card, drag-and-drop selected text, Tools > Spelling and grammar check
  (step through misspellings, Ctrl+Alt+X), copy/paste formatting (Ctrl+Alt+C / V), View > Theme
  (light; dark with paper-white pages; or dark pages too, on screen only, never in prints or
  PDFs), full screen (F11), fonts menu with each family in its own face (recent fonts, More fonts
  to search them all), and crash-recovery autosave snapshots.
- **Files:** open DOCX/ODT/DOC/RTF/Markdown/HTML/text, recent documents, File > New window
  (Ctrl+Shift+N), Make a copy, Rename; version history (a copy kept on every save, newest 50: restore or open a copy,
  Ctrl+Alt+Shift+H); save DOCX/ODT; download PDF/RTF/EPUB/TXT/MD/HTML; print dialog with live
  vector page preview thumbnails (CUPS printers via `lpr`, paper size/media, page ranges, copies,
  two-sided, Save as PDF, or open in PDF viewer); rich copy/paste with other apps (HTML), paste
  from Google Docs and browsers; drag a file onto the window to open it (or an image to insert
  it). DOC files are imported and saved as DOCX, as Google Docs does.

## AI agents (MCP)

Everything you can do in the window, an agent can do too. `quire mcp` is a [Model Context
Protocol](https://modelcontextprotocol.io) server on stdio; add it to any MCP client:

```json
{ "mcpServers": { "quire": { "command": "quire", "args": ["mcp"] } } }
```

It drives the newest Quire window (or one you `attach` to by pid), launching one when none is
open; `launch` with `headless: true` (or `quire mcp --headless`) runs it offscreen. Two kinds of
tools:

- **Document tools**, exact and fast: `read_document` (paragraph paths, styles, lists, tables,
  runs with formatting), `get_text`, `get_state` (selection, caret formatting, open dialog/menu,
  prefs), `select` (by text, paragraph, positions), `insert_text`, `press_key`, `format_text`,
  `format_paragraph`, `find`/`replace`, `open_document`, `save_document`, `export_document`
  (PDF, DOCX, ODT, RTF, EPUB, Markdown, HTML, text), `insert_image`, `proofread` (every spelling
  and grammar issue with its suggestions), comments, suggestions,
  `page_setup`, `set_preference`, and `run_command`, which runs any of the ~170 menu, toolbar
  and shortcut commands by name (`list_commands` lists them with their arguments).
- **UI tools**, for everything else, exactly as a person would: `ui_tree` (what's on screen, with
  names, keys, bounds and actions), `ui_click`, `ui_action`, `ui_type`, `ui_key`, `ui_drag`,
  `ui_scroll`, `ui_hover`, `ui_focus`, raw `ui_input` events (file dialog answers, pastes),
  `ui_wait`, and `screenshot`.

Under the hood each window serves an owner-only control socket in `$XDG_RUNTIME_DIR/quire/`
(`<pid>.ctl`, handled on the UI thread like a menu click). Windows `quire mcp` launches also
serve Rune's inspector (`<pid>.ui`, in builds with the `tooling` feature, which releases have)
for the UI tools; their file dialogs are answered with `ui_input` rather than shown. Windows you
open yourself keep real file dialogs, so agents attached to them get the document tools and
screenshots but not synthetic input. `QUIRE_NO_AGENT=1` turns all of it off.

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

Paragraphs are shaped once (Parley) and cached by revision. An edit reshapes only the paragraph it
touched, and pagination over cached lines is ~1 ms. Large documents open with a streaming XML pull
parser, lazy ZIP decompression for untouched media/parts, and visible-first incremental layout
(pages 1–6 laid out immediately for instant first frame, rest finished in idle ticks). Measured
with `quire-cli bench` on the release build:

- **1-page DOCX:** 0.19 ms open, 1.93 ms layout
- **30-page DOCX:** 0.52 ms open, 3.20 ms first 6 pages, 0.17 ms cached relayout
- **208-page DOCX:** 3.83 ms open, 3.21 ms first 6 pages (7.0 ms total vs ~12.8 ms `nvim --headless`)
- **7.3 MB media-heavy DOCX (20 images):** 1.79 ms open (0/20 media decompressed on open)
- **Typing in a 59-page doc with 142 tables:** 3.0 ms/frame median, 3.9 ms p95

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

## Roadmap

See [todo.txt](todo.txt) for ongoing work — notably expanding the real Microsoft Word `.word.pdf`
ground-truth corpus (`tools/word-render.ps1`) to drive every compatibility fixture toward 0.0%
pixel difference against Word.
