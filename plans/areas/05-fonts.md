# 05. Fonts: choosing, replacing and embedding
Which font file draws each character: the four font settings of a run, fallback for missing characters, replacement of missing fonts, embedded fonts. Theme fonts' inheritance is in [25](25-styles-and-themes.md), measurements in [04](04-font-measurements.md), scripts in 62 to 65.

## Settings
- **Fonts of a run** `w:rFonts`: `w:ascii`, `w:hAnsi`, `w:eastAsia`, `w:cs`, each a name of up to 31 characters. Theme names win on the same element: `w:asciiTheme`, `w:hAnsiTheme`, `w:eastAsiaTheme`, `w:cstheme` with `majorAscii`, `majorHAnsi`, `majorEastAsia`, `majorBidi`, `minorAscii`, `minorHAnsi`, `minorEastAsia`, `minorBidi`. Absent at every level: Times New Roman.
- **Hint** `w:hint`: `default`, `eastAsia`, `cs`. Microsoft's notes have a table of Unicode blocks: with `eastAsia` Greek, Cyrillic, punctuation, symbols and some Latin letters move to the Asian font, a few of them only if the run's language is Chinese. Hebrew, Arabic, Syriac and Thaana without `w:rtl` or `w:cs` use `ascii`.
- **Complex text** `w:cs` or `w:rtl` on the run: the whole run uses the `w:cs` font.
- **Font table** `w:fonts`, `w:font` with `w:name` (1 to 31 characters, any case; `@` in front for vertical text):
  - `w:altName` (one name, commas don't split it)
  - `w:panose1`: 10 bytes
  - `w:charset`, `w:val`: 00 ANSI, 01 default, 02 symbol, 4D Mac, 80 Shift-JIS, 81 Hangul, 82 Johab, 86 GB2312, 88 Big5, A1 Greek, A2 Turkish, A3 Vietnamese, B1 Hebrew, B2 Arabic, BA Baltic, CC Cyrillic, DE Thai, EE Eastern European, FF OEM. Or `w:characterSet`, which Microsoft says Word ignores: `iso-8859-1`, `macintosh`, `shift_jis`, `ks_c-5601-1987`, `KS_C-5601-1992`, `GBK`, `Big5`, `windows-1253`, `iso-8859-9`, `windows-1258`, `windows-1255`, `windows-1256`, `windows-1257`, `windows-1251`, `windows-874`, `windows-1250`
  - `w:family`: `decorative`, `modern`, `roman`, `script`, `swiss`, `auto`. `w:pitch`: `fixed`, `variable`, `default`. `w:notTrueType`
  - `w:sig`: `w:usb0` to `w:usb3` (`usb1`, `usb2`), `w:csb0`, `w:csb1`
- **Embedded files** (1% of documents) `w:embedRegular`, `w:embedBold`, `w:embedItalic`, `w:embedBoldItalic` with `r:id`, `w:fontKey` (its GUID scrambles the first 32 bytes) and `w:subsetted`. When saving: `w:embedTrueTypeFonts`, `w:embedSystemFonts`, `w:saveSubsetFonts`.
- **Substitute by size** `w:subFontBySize`. **Languages of theme fonts** `w:themeFontLang` with `w:val`, `w:eastAsia`, `w:bidi`.

## Not in the file
- The table of blocks above, and what it leaves out: blocks added later, emoji, supplementary planes, private use.
- How a name finds a file: family and full names, translated names, style names (`Arial Bold`, `Arial Narrow`, `ArialMT`), case, spaces at the ends; Windows' own substitutes (`Helvetica`, `Times`, `MS Shell Dlg`, `Arial CE`); Office's cloud fonts, downloaded in the background.
- Choice of a stand-in by panose, family, pitch, character set, and the table built into Word. Fallback for one missing character, by block, language and the look of the font; whether neighbours change it. Font for emoji, with and without U+FE0E and U+FE0F, in colour or black.
- "Font Substitution" in Word's options: the user's own table. Word's session: the first document that names a font can settle its replacement, its font-table entry and its embedded file for the rest.
- Licence bits of fonts (`fsType`) that forbid embedding. Embedded faces that don't match the name.

## Where it can be set
Direct, character style, paragraph style, defaults, table style and its conditions, numbering level, paragraph mark, symbol (`w:sym`, [14](14-symbols.md)), theme with its fonts for 30 and more scripts.

## Works together with
Language (62 to 65), bold and italic faces (7), kerning (replaced fonts are kerned another way, 6), line height (4, 20), symbols (14), bullets (26), fields, equations (66), old files (70).

67 replaced fonts in charts; 68 and in SmartArt. Also 45, 52, 57, 60, 71, 73, 74, as their entries say.

## Extremes
No font at all; empty and blank names; 31, 32 and 200 characters; a name with a comma; only `w:ascii` set; a theme name and a plain name on different levels; Times New Roman as `w:eastAsia`, which has a rule of its own; a font without letters; one that lacks only bold; a missing font with each family, pitch, character set and panose; an embedded font that's also installed, damaged or only a part; two documents with different embedded files of one name.

## Questions for step 2
1. Which of the four fonts does each Unicode block use, for each `w:hint`, language and Asian font? Is Microsoft's table right, and what about blocks it doesn't name?
2. Does a character without letters of its own (space, punctuation, digits, marks) go with its neighbour?
3. For a missing font: in what order do `w:altName`, Windows, panose, `w:sig`, `w:notTrueType`, character set, family, pitch and the name itself count, and what is the result for each?
4. For a missing character: which font, by block, language, font and position in a row?
5. Two documents in one session name the same missing or embedded font, with other entries in the font table: does the first settle it for the second? What is the result in a fresh session?
6. Which names does Windows or Word treat as installed though no file has them?
7. When is an embedded font used, by which of its names is it found, which are refused (licence, damaged, a part only), and what if the letter isn't in it?
8. How is the theme's font chosen: script, `w:themeFontLang`, the run's language, Windows' language?
9. Does `w:characterSet` count in strict files?
10. When is emoji drawn in colour, and in which font? In any colour font: which parts take the text's colour, also an automatic one, and is the letter lines or a picture in the PDF?
11. Does `w:subFontBySize` do anything today?
