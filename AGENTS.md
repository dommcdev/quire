# Quire — Agent Guidelines & Project Goals

## Core Goals

1. **Google Docs feature parity — without unnecessary complexity**
   - Aim for the full feature set of Google Docs: a complete, everyday local word processor with Google Docs' clean look, feel, and ergonomics.
   - Keep the UI and codebase simple, direct, and uncluttered. Never bolt on enterprise ribbon bloat or over-engineer abstractions. Follow existing patterns across the workspace.

2. **Pixel-perfect DOCX compatibility with Microsoft Word**
   - Rendered output (on screen and in PDF export) must match Microsoft Word down to the pixel: line breaks, line heights, paragraph spacing, pagination, tables, borders, wrapping, headers/footers, equations, shapes, WordArt, and charts.
   - Round-trip editing must be lossless: untouched parts, styles, numbering, drawings, charts, custom XML, and unknown properties are preserved verbatim in valid OOXML schema order.
   - Every visual or pagination discrepancy against Microsoft Word is a bug to isolate into a minimal fixture and fix in the layout or format engine.

3. **Automated DOCX compatibility testing**
   - Maintain a repeatable compatibility harness (`quire-cli compat` + `tests/compat/` + `tools/word-render.ps1`) that verifies:
     - **Word reference comparison:** pixel-diff Quire's rendered PDF pages against real Microsoft Word reference PDFs (`<fixture>.word.pdf`), reporting page count, page size, pixel diff %, and red-highlighted diff images.
     - **Round-trip pixel stability:** `open → save → open → pdf` must produce 0.000% pixel difference against `open → pdf`.
     - **LibreOffice cross-check:** optional `--lo` comparison on Linux when a Word reference PDF is not yet present.
   - Whenever fixing a layout or DOCX parsing bug, add a focused regression test in `crates/quire-layout/tests/` or `crates/quire-formats/tests/` (and a fixture when relevant).

4. **Neovim-grade open and startup speed**
   - Opening a document in Quire must feel no slower than opening a `.txt` file in Neovim.
   - Never do redundant work on startup or file open:
     - Initialize `FontSystem` / fontconfig once and reuse `Engine` across document opens (only clearing the paragraph layout cache).
     - Never create and lay out a throwaway empty document before opening the CLI file argument.
     - Never lay out twice on open; avoid redundant full-document copies or blocking image decoding on the open path.
   - Keep editing latency sub-frame (~1–4 ms per keystroke on large documents) via per-paragraph revision caching and virtualized page rendering.

For large parallel compatibility work with many agents, read `docs/swarm.md` first (method, findings, model notes).

## Workspace Layout

| Crate | Purpose |
|---|---|
| `crates/quire-model` | Document tree (`Arc`-shared blocks, DOCX units: twips, half-points, EMUs), style cascade, lists, revisions, undoable `Editor` |
| `crates/quire-layout` | Font resolution & metric substitution (bundled Carlito/Caladea), Parley shaping, Word line-breaking & pagination, tables, math, display list, hit testing |
| `crates/quire-formats` | Native DOCX read/write (lossless preservation), native ODT read/write, legacy DOC read, HTML & Markdown import/export |
| `crates/quire-pdf` | PDF export directly from `DocLayout` display list via `krilla` (subset embedded fonts) |
| `crates/quire-cli` | CLI tools: `info`, `convert`, `text`, `pdf`, `metafile`, `fixtures`, `compat` |
| `app` | Rune GPU-rendered native Wayland UI (`chrome`, `canvas`, `cmd`, `keys`, `state`, `comments`, `history`, `prefs`, `theme`) |

## Commands

```sh
# Run all tests
cargo test --workspace

# Inspect document stats & open/layout timings
cargo run --release -p quire-cli -- info path/to/file.docx

# Generate standard DOCX layout test fixtures and run compatibility checks
cargo run --release -p quire-cli -- fixtures tests/compat
cargo run --release -p quire-cli -- compat tests/compat

# Headless UI snapshot (Rune tooling)
cargo build --release -p quire --features tooling
target/release/quire --snap /tmp/opencode/snap.png --settle -- path/to/file.docx
```

## Coding Conventions

- Keep changes minimal, idiomatic, and consistent with surrounding code.
- Avoid adding new external dependencies unless genuinely necessary.
- Verify changes with `cargo test --workspace` and (for UI/layout changes) headless snapshots or `quire-cli compat`.
