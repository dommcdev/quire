# 04. Font measurements: widths and line heights
What Word reads from a font file: widths of letters, height above and below the line, the gap between lines. Which font it is, is in [05](05-fonts.md); how widths become positions in [06](06-letter-positions.md); how heights become lines in [20](20-line-spacing.md).

## Settings
- **No gap between lines** `w:noLeading` (3 files, old modes). **Width of a space** `w:wpSpaceWidth`: (ascent + descent) / 3 in proportional fonts. **Printer's widths** `w:usePrinterMetrics` (8).
- **Fractions of widths** `w:printFractionalCharacterWidth`: Microsoft says Word ignores it.
- `w:compatSetting` `usePre2018iOSMacLayout`: old Mac measurements of some fonts.

## Not in the file
- **Heights:** `OS/2` `usWinAscent`, `usWinDescent`, `sTypoAscender`, `sTypoDescender`, `sTypoLineGap`, `fsSelection` bit 7 (USE_TYPO_METRICS), `hhea` `ascender`, `descender`, `lineGap`, `head.unitsPerEm`, bounding box, and tables made for print: `VDMX`, `hdmx`, `LTSH`.
- **Widths:** `hmtx`, `HVAR`, hinting programs at the printer's size, `GPOS` corrections, zero-width marks, missing letters (`.notdef`).
- **Lines and marks:** `post` underline, `OS/2` strikeout, superscript and subscript sizes, `xAvgCharWidth` (11, 8, 10).
- **Kinds of font:** TrueType, OpenType with PostScript outlines (CFF, CFF2), collections (.ttc), variable fonts and their named styles, symbol fonts (`cmap` 3,0), bitmap fonts (.fon) and bitmaps inside fonts, colour fonts (COLR, CBDT, SVG), Type 1 (no longer supported), cloud fonts.
- **Simulated styles:** when a family has no bold or italic face, Word makes one, which changes widths and perhaps heights (7).
- Exceptions by font: Asian fonts get extra height (63), Cambria Math, fonts with wrong tables, `@` fonts for vertical text.
- Characters with fixed widths by rule, whatever the font says: no-break space, en, em and thin spaces, tabs.
- Kind of Windows text routine used (GDI or DirectWrite) and the printer's resolution.

## Where it can be set
By choosing a font: `w:rFonts` anywhere a run's settings can stand.

## Works together with
Size (7), fallback for a single letter (5), raised text (8), grid (45), exact heights (20), scaled width (10), turned text (38, 63), equations (66).

Also 06, 15, 28, 52, 57, 62, 65, 67, 68, 73, 74, as their entries say.

## Extremes
Every installed font at 1, 8, 11, 72, 400 and 1638 pt; fonts with zero, negative or huge gaps; units per em of 256, 1000, 2048, 4096 and 16384; a font whose three sets of heights all differ; letters wider than the page; an empty line; a line with only a space, a mark or a missing letter.

## Questions for step 2
1. Which numbers give ascent, descent and gap, for each kind of font, and is there any font (Asian, symbol, maths, CFF, variable) where the rule is another?
2. Do `VDMX` and `hdmx` still matter, and where?
3. Which widths decide line breaks and which are printed? For which fonts and sizes do hints change them?
4. At which sizes, in each font, do widths and line heights stop following the hints, above all at 4 to 14 pt and at the limits in the font's `gasp` table?
5. How tall and wide are simulated bold and italic? Does the gap vanish in some fonts, as seen in one?
6. Which spaces and marks get a width by rule?
7. Do `w:noLeading`, `w:wpSpaceWidth`, `w:usePrinterMetrics` and `w:printFractionalCharacterWidth` still change anything, in which mode?
8. Which face does a variable font give for bold and for its named styles, and does its optical size (`opsz`) follow the size of the letters?
