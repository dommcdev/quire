# Reference environment

What produced the Word PDFs that Quire is measured against, what repeats in them, and how exactly they can be compared. Measured on 28 and 29 December 2026 with [`tools/exact.py`](../tools/exact.py).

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

`sweep/environment.py` in the local lab takes this snapshot; the full one, with every font hash and the print ticket, is `sweep/phase2-tools/environment-20261228.json`. Nothing in it changed between 25 and 29 December. `tools/environment.json` is the short form that the [merge gate](gate.md) requires.

### Fonts on this side

Exact runs must use the same font files as Word: `FONTCONFIG_FILE=../quire-corpus/fonts/reference.conf`. Every file it adds matches Windows by hash.

Since 31 December it holds exactly the 2,177 font files of the reference machine and none of this machine's own. Before, Quire could use Linux fonts that Word doesn't have (mostly Liberation, where Word took Times New Roman or Arial) and lacked fonts that Word has. The same build went from 423 to 457 exact documents through this alone, and one was lost.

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

Office installed an update on the evening of 23 December 2026. Everything exported before that came from an older Word. That was the cause of the mismatches found on 28 December, and it affected 1,730 LibreOffice references of 17 December and the 27 fixtures. The web documents and sweeps are newer.

All of them were exported again. The fixtures still match exactly. Of the 1,730, **87 had changed** and 1,643 are exact:

| What changed | Documents |
| --- | ---: |
| Another font replaces a missing one: a new session each time instead of a shared one, fonts Office has downloaded since, or the new Word | 30 |
| Letters in some lines moved, by up to about 0.5 pt, in the same font; in two documents a line breaks elsewhere | 22 |
| Shapes, old metafile pictures and form controls, mostly by less than 0.5 pt | 22 |
| Text that shows the date, time or folder of the export, or that differs each time | 12 |
| The prompt of an empty content control | 1 |

The second and third groups repeat in today's Word, so the update is the likely cause. How it changed them wasn't studied.

- 1,665 documents that name a missing font, or are binary, got a Word session each. For 17 documents a shared session gives another result than their own.
- 30 documents can't be exact references: 16 LibreOffice and 14 web documents. They show the day of the export or differ between exports. The lab lists them in `quire-corpus/unusable.json`, and the gate skips them.
- The old PDFs are in `quire-corpus/lo-references-20261217/` with their hashes. The scripts and all comparisons are in `sweep/phase2-gate/`.
- The 904 web references of 24 December were printed again on 30 December, in another order. 46 had changed and were replaced (old ones in `quire-corpus/web-references-20261224/`); the new ones came out the same twice, in opposite orders. Five have other fonts now, two show the date, and the cause of the rest is unknown. In 11 documents the result depended on what else Word had printed, so they are listed as unusable. The script is `quire-corpus/trials/reprint/reprint.py`.

## Which Word made a reference

`word-render-remote.sh` writes `word-build.json` next to the PDFs: the Word and Windows build and the SHA-256 of each reference. It refuses to add to a folder made by another build, one without a record, or one whose references have changed. `tools/references.py check DIR` tests a folder. Results that `swarm.py word` keeps are separate for each build.

Files named in `DIR/word-render.alone` get a Word session of their own.

## Updating Word on purpose

Word's debug logs and usage tracking are **blocked** since 29 December 2026, because they wrote about 5 MB for every document printed. Files stand in for the folders `Temp\Diagnostics\WINWORD` (also in `C:\Windows\Temp`, where Word went next), `Microsoft\Office\OTele` and `Microsoft\Office\16.0\UsageMetricsStore` in the user's local app data, and Windows neither tracks recent documents nor reports deleted files to its disk (`fsutil behavior set DisableDeleteNotify 0` undoes that). To undo it, delete those files, rename the `.off` folders back and remove `Start_TrackDocs`. All 65 PDFs exported before and after were the same. Check this again after an Office update.

The Windows VM's disk uses `cache='unsafe'` since 30 December 2026: Windows' forced saves no longer reach the SSD at once, which cut writes while printing from 135 to 47 MB a minute. If the host crashes or loses power while the VM runs, its disk may be damaged. There is no backup (Dominic's choice): set the VM up again from this document then. All 65 PDFs printed before and after were the same.

Office and Windows updates are **off** since 29 December 2026 (`sweep/updates-off.ps1` in the lab; `updates-on.ps1` turns them on again). Update about monthly, when no agent needs Word:

1. Hold the Word lock, run `updates-on.ps1`, install the updates, restart, run `updates-off.ps1`.
2. Take a snapshot with `sweep/environment.py` and compare it with the last one.
3. Export the fixtures and the whole corpus into **new** folders, as `sweep/phase2-gate/refresh.py` does: once in shared sessions so that Office can download fonts, then for good with separate sessions.
4. Compare old and new with `tools/exact.py` and group what changed. Documents that differ between two new exports go into `unusable.json`.
5. If the changes are understood, copy the old references to a dated folder, check the copy, replace them, and run `gate.py environment --record` and `gate.py baseline`. Otherwise go back to the old build and keep updates off.

A rule measured with an older Word stays valid only if its stored cases still match.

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
