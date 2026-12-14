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

- **Chrome:** title, File/Edit/View/Insert/Format/Tools/Help menu bar, the pill toolbar (undo/redo,
  find, zoom, paragraph style, font, size −/+, bold/italic/underline, text and highlight colour,
  link, image, table, align, line spacing, checklist/bullets/numbers, indent, clear formatting),
  document outline, ruler, right-click menu.
- **Text:** fonts, sizes, bold/italic/underline/strikethrough, super/subscript, colours,
  highlight, capitalization, links (Ctrl+click follows), clear formatting.
- **Paragraphs:** Normal text, Title, Subtitle, Heading 1–6; alignment; line spacing; space
  before/after; indents; bulleted, numbered and checklists with Google Docs' autoformat (`* `,
  `1. `, `[] `, `# `); tabs and tab stops.
- **Structure:** tables (insert, rows/columns, delete), inline images, page and section breaks,
  columns, headers and footers with page numbers, footnotes, table of contents.
- **Page setup:** Letter/A4, portrait/landscape, margins.
- **Tools:** find and replace, word count, spell check with suggestions (system Hunspell
  dictionaries; on Arch `pacman -S hunspell-en_us`).
- **Files:** open DOCX/ODT/DOC/Markdown/HTML/text; save DOCX/ODT; download PDF/TXT/MD/HTML;
  print (through the system PDF viewer); rich
  copy/paste with other apps (HTML), paste from Google Docs and browsers; drag a file onto the
  window to open it (or an image to insert it). DOC files are imported and saved as DOCX, as
  Google Docs does.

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
| `crates/quire-cli` | `quire-cli info FILE…`, `convert IN OUT`, `text FILE`, `pdf IN OUT.pdf` |
| `app` | The Rune app: chrome, canvas, keys, commands |

Every Rune app runs headless for checks: `cargo build --release -p quire --features tooling`, then
`target/release/quire --snap out.png --settle -- file.docx` or `--script events.json`.

## Not yet

A native print dialog (Print opens the PDF in your viewer); comments (preserved, not shown); suggesting mode / tracked changes
(accepted on open); version history; image resizing handles and text wrap around floating
images; drawings, shapes and text boxes (preserved, not drawn); equations (shown as text); table
cell merge, cell colours and column resizing; table style conditional formats; paste of images.
