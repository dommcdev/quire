# Quire

Quire is a fast, native word processor for local files. It pairs a clean, Google Docs–style editor with a layout engine built to match Microsoft Word.

Quire is under active development. We compare its output with Microsoft Word on thousands of documents. Some files still wrap or paginate differently.

![The Quire editor with a document outline, ruler and formatting toolbar, showing a report with headings and an illustration](docs/screenshots/editor.png)

| Tables and lists | Dark mode |
| --- | --- |
| ![A document in Quire with a bulleted list and a shaded table](docs/screenshots/table.png) | ![The Quire editor in dark mode with dark pages](docs/screenshots/dark-mode.png) |

## Install

### Linux

Install the latest nightly into `~/.local` on a system with glibc 2.28 or newer:

```sh
curl -fsSL https://raw.githubusercontent.com/dommcdev/quire/main/install.sh | sh
```

For a stable build, download `quire-x86_64-linux.tar.gz` from [Releases](https://github.com/dommcdev/quire/releases) and unpack it. Run `quire/quire` to open the editor.

### macOS

Look for `quire-arm64-macos.zip` in [versioned releases](https://github.com/dommcdev/quire/releases). Unzip it and drag **Quire.app** to Applications. The archive also contains `quire-cli`. Nightlies are Linux-only.

The Mac app is ad hoc signed and has not been notarized by Apple. If macOS blocks the first launch, see [Apple’s instructions for opening apps from outside the App Store](https://support.apple.com/en-us/102445).

## Features

- **Write and edit** with paragraph styles, an interactive ruler, a document outline, and spelling and grammar checks.
- **Lay out pages** with tables, columns, wrapped images, footnotes, headers and footers. Switch to pageless mode for a continuous view.
- **Review changes** with threaded comments, suggestions, document comparison and local version history.
- **Work across formats.** Edit DOCX and ODT, import older DOC files, and export PDF using the same layout you see on screen.
- **Automate documents** with `quire-cli` or connect an MCP client to `quire mcp`.

## Developing

Install [stable Rust](https://rustup.rs/) and clone the repository. Cargo fetches the pinned version of [Rune](https://github.com/anomalyco/rune), the native UI framework.

```sh
git clone https://github.com/dommcdev/quire.git
cd quire
cargo run --release -p quire
cargo test --workspace
```

To open a file or export it from the command line:

```sh
cargo run --release -p quire -- example.docx
cargo run --release -p quire-cli -- pdf example.docx example.pdf
```

See the [project plan](PLAN.md), [current tasks](TODO.md) and [Word compatibility tests](tests/compat/README.md).

## License

[MIT](LICENSE). Bundled [fonts](assets/fonts/) and the [English dictionary](assets/spell/README_en_US.txt) carry their own licenses, and so does the PDF writer in [vendor](vendor/README.md).
