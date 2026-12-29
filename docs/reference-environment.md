# Reference environment

What produced the Word PDFs that Quire is measured against, what repeats in them, and how exactly they can be compared. Measured on 28 December 2026 with [`tools/exact.py`](../tools/exact.py).

## What it is

| Part | Value |
| --- | --- |
| Word | Microsoft 365, 16.0.20729.20116, driven through COM |
| Windows | 26300.10251, English (United States) for both locale and interface |
| Printer | Microsoft Print to PDF, Letter, 600 dpi. Word lays text out for it. |
| Export | `Documents.Open` read-only, then `ExportAsFixedFormat(path, 17)` with every other option left at its default ([`word-render.ps1`](../tools/word-render.ps1)) |
| Compatibility mode | Whatever the document says. Files are never converted, so each result has to name its mode. The 27 fixtures are all mode 15. |
| Normal template | SHA-256 starts `e03ea28c` |
| Fonts | 369 Windows and 1,808 Office font files, each recorded by SHA-256 |
| Renderer for pixels | MuPDF 1.28.7 (`pymupdf==2.3`), 8-bit antialiasing, RGB, annotations off |

`sweep/environment.py` in the local lab takes this snapshot; the full one, with every font hash and the print ticket, is `sweep/phase2-tools/environment-20261228.json`. Nothing in it changed between 25 and 28 December.

### Fonts on this side

Exact runs must use the same font files as Word: `FONTCONFIG_FILE=../quire-corpus/fonts/reference.conf`. Every file it adds matches Windows by hash.

| Font | Version | SHA-256 | Font | Version | SHA-256 |
| --- | --- | --- | --- | --- | --- |
| Arial | 7.07 | `edfbd22a3d08` | Cambria | 6.99 | `84e70ccc1664` |
| Times New Roman | 7.13 | `0bf1b21b27b3` | Georgia | 5.59 | `38dffcaf1fac` |
| Courier New | 6.95 | `e4a66a025971` | Verdana | 5.33 | `6a8481fe107e` |
| Calibri | 6.27 | `57e93ff14357` | Tahoma | 7.05 | `9af03d4ad44a` |
| Aptos | 2.01 | `95980114fcfd` | Symbol | 5.01 | `bbf1192965e5` |

Linux packages of "Microsoft core fonts" hold editions from around 2000 (Arial and Times New Roman 2.82). Most letters are the same, but about 230 other outlines and 34 widths differ, and they lack the newer kerning tables.

## What repeats

The 27 fixtures were exported twice in one Word session, in two fresh sessions, and after 24 other documents in a session.

| Compared | Result |
| --- | --- |
| Raw bytes | Never equal: dates and document IDs |
| Bytes without dates and IDs | 27 of 27 equal in every combination |
| Glyphs, lines, shapes, images | 27 of 27 exact in every combination |
| Pixels at 150 and 600 dpi | 0 differ in every combination |

**One thing depends on the session: a font that isn't installed.** The first document that names it decides its replacement for the rest of the session. The same made-up font became Cambria if the first document's font table described it as a serif font, and Calibri otherwise, even for later documents that describe it differently. Export documents with missing fonts in a session of their own.

**Fields that show the time or date** change with every export. They can't be exact references.

### Do stored references still match?

| Stored references | Exported again | Exact |
| --- | ---: | ---: |
| Fixtures | 27 | 27 |
| Web documents, 24 December | 14 | 14 |
| Web and LibreOffice documents naming a missing font | 24 | 24 |
| Sweeps, 25–27 December | 12 | 12 |
| Other LibreOffice documents, nearly all 17 December | 30 | 26 |

All four that changed were first exported on 17 December. One shows the time. One used a theme font that Office hadn't downloaded yet. Two contain SmartArt, one with another font and one with shapes up to 0.2 pt away; both now repeat, and why they changed is unknown. So the 17 December batch (1,731 references) isn't fully trustworthy: export a document again before studying it.

## What to pin

Word's automatic updates are **on**, on the Current Channel, and Windows updates aren't paused. Any update can change the reference silently. Nothing was changed here; these need a decision:

1. Turn off Office updates and pause Windows updates, then update deliberately: snapshot, export the fixtures, compare, and only then accept the new version.
2. Take the snapshot with every batch, and refuse to mix results from different ones. `sweep.py` already does; `word-render-remote.sh` doesn't.
3. Before exporting, open a document once so that Office can download its fonts, then export in a new session.

## Tolerance

Two results are kept apart. **Pixels** have no tolerance. **Layout** allows only for the rounding of numbers in Word's PDF:

- Word prints about five significant digits: `72.024`, `709.54`. From 100 pt up the last digit is 0.01 pt, so a printed position is up to 0.005 pt from the one Word used. 0.001 pt more covers 32-bit arithmetic. The tolerance is **0.006 pt**.
- Font sizes, positions and advances all use it. The far edge of a line or shape is a sum of two printed numbers and gets twice as much.
- From 1,000 pt up it would be 0.051 pt. That follows from the pattern and hasn't been observed, since few pages are that large.
- One printer dot at 600 dpi is 0.12 pt, twenty times the tolerance. A real rounding difference can't hide in it.
- Colours must agree within 0.003, less than one step of 8-bit colour.

A difference within the tolerance can still cross a pixel edge or a shade. Such pixels count as different and are labelled `rounding` or `colour rounding`.

## Known limits

- Both results are needed. A small change to a letter's outline can leave every pixel the same even at 1,200 dpi, and a line in the wrong drawing order only shows in pixels.
- MuPDF ignores hinting programs. If they differ, the tool adds a note, because another viewer may use them.
- The printer comes from the Windows default. Word's own choice wasn't queried separately.
- Hidden text, bookmarks, links, tags and other parts that aren't drawn aren't compared.
- Only this Word, Windows, locale and printer were tested.
