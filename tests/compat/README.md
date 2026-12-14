# DOCX Compatibility Test Suite

Quire aims for pixel-perfect DOCX rendering and lossless round-trip parity with Microsoft Word.

## Workflow

1. **Generate the standard layout fixtures** (or drop any real-world `.docx` files here):
   ```sh
   cargo run --release -p quire-cli -- fixtures tests/compat
   ```

2. **Generate Microsoft Word ground-truth PDFs** (`<name>.word.pdf`):
   - On Windows with Microsoft Word installed:
     ```powershell
     .\tools\word-render.ps1 tests\compat
     ```
   - Or export from Word / Word Online and save beside each fixture as `<name>.word.pdf`.

3. **Run pixel-diff & round-trip compatibility checks on Linux**:
   ```sh
   cargo run --release -p quire-cli -- compat tests/compat --out /tmp/opencode/compat-diffs
   ```
   - Always verifies **round-trip pixel stability** (`open → pdf` vs `open → save → open → pdf` must be `0.000%` pixel diff).
   - Whenever `<name>.word.pdf` exists, compares every page pixel-by-pixel against Microsoft Word and writes red-highlighted diff images to `--out`.
   - Pass `--lo` for a secondary cross-check against LibreOffice when `.word.pdf` references are not yet present.
   - Prints open and layout times for every fixture to track Neovim-grade open speed.
