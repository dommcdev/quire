# 64. Arabic and Hebrew
Right-to-left paragraphs and runs, mixed directions, joined letters, stretching, marks. Also Persian, Urdu, Kurdish, Syriac, Thaana, N'Ko, Yiddish. 2% of documents.

## Settings
- **Paragraph's direction** `w:bidi`. Sections, tables and columns have their own: 40, 28, 42.
- **Run** `w:rtl`: complex text read right to left. `w:cs`: complex font and size, without changing direction.
- **Settings used in such runs:** `w:bCs`, `w:iCs`, `w:szCs`, `w:rFonts` `w:cs` and `w:cstheme`, `w:lang` `w:bidi`: `ar-SA` (20 files), `fa-IR` (9), `ar-EG`, `ur-PK`, `he-IL`.
- **Direction marks in the file** `w:dir`, `w:bdo` with `w:val` `ltr`, `rtl`.
- **Alignment** `w:jc`: `left` and `right` change sides; `both`, `lowKashida` (9 files), `mediumKashida`, `highKashida`, `distribute`. Microsoft: `both` isn't the same as `lowKashida`.
- **Indents** `w:start`, `w:end`, `w:left`, `w:right` (18).
- List numbers `hebrew1`, `hebrew2`, `arabicAlpha`, `arabicAbjad`, to which Word adds marks without width (27).

## Not in the file
- **Order of text:** Unicode's rules (UAX #9) for numbers, signs, brackets in pairs, and Word's own way, where the run's `w:rtl` decides for signs and spaces. U+200E, U+200F, U+061C, U+202A to U+202E, U+2066 to U+2069.
- **Digits:** option "Numeral" of the program: Arabic, Hindi, Context, System; Persian and Urdu forms by language or font.
- **Shaping:** joins (`init`, `medi`, `fina`, `isol`, `rlig`, `calt`, `mset`), lam-alef, marks (`mark`, `mkmk`), letters that step down in Nastaliq fonts (`curs`), joins across runs, colours and sizes; U+200C, U+200D, U+0640; typed forms of U+FB50 to U+FEFF; old fonts without tables.
- **Kashida:** where a line may stretch, in which order, how far, with which glyph; whether a font's `JSTF` table counts.
- Mirrored signs; Hebrew points and accents, upright Latin quotation marks in Hebrew; "Diacritics" colour and display option.
- Underline, highlight, borders, letter spacing in joined text. Simulated bold and italic (which way does it lean?).
- Line breaks: same rules as Latin? Hyphens, maqaf U+05BE.
- Printing: mirrored rounding, one dot further in earlier notes; order of text in the PDF.

## Where it can be set
`w:bidi`: paragraph, style, defaults, table style. `w:rtl`, `w:cs` and others: run, character and paragraph style, paragraph mark; Microsoft: `w:cs` and `w:rtl` don't count in styles.

## Works together with
Alignment, indents, tabs and leaders (17 to 19): mirrored. Lists (26, 27): number on the right. Borders' left and right (22), frames and drop caps (24), columns (42), tables with `w:bidiVisual` (28), cells, notes, page numbers, objects' inside and outside, fields and links inside a line, equations, text boxes, old files with code pages (70), fallback fonts (5).

07 size, bold and slant of complex text. 09 small capitals on joined letters. 59 contents and indexes from the right. Also 06, 10, 11, 12, 13, 14, 31, 32, 34, 37, 38, 39, 44, 48, 50, 57, 60, 67, 68, 73, 74, as their entries say.

## Extremes
English in Arabic in English, three levels deep; only signs or numbers in a right-to-left line; phone numbers, dates, 50%, −5, 1/2; brackets split by a change of run; `w:rtl` on English and none on Arabic; `w:bidi` off with all runs right to left; 61 nested embeddings and unclosed ones; five marks on a letter; letter spacing of ±5 pt; kashida in one-word lines; a tab between directions.

## Questions for step 2
1. In which order does Word put each mix of letters, digits, signs, spaces and tabs, given `w:bidi`, `w:rtl`, `w:dir`, `w:bdo` and marks? Where does it leave UAX #9?
2. Which characters in an `w:rtl` or `w:cs` run take the complex font, size and bold?
3. Which digits are drawn, by option, language, font and neighbours?
4. How are widths, marks, joins and kerning placed in each common font, also across runs?
5. Where and how far does each kind of kashida stretch, by font and mode, and what does `both` do?
6. What's mirrored: indents, tabs, leaders, borders, `w:bar`, numbers, drop caps, frames, line numbers?
7. Where do lines start and end to the dot?
8. What do letter spacing, width, fitted text, small capitals, underline and shadow do to joined letters?
9. Which features of `w14:` settings (ligatures, digits, style sets, alternates) and which text effects are obeyed, and do joins and marks stay whole?
10. Which fonts replace a missing one, and do Syriac, Thaana and N'Ko follow the same rules?
11. Do direction and alignment of a paragraph differ between transitional and strict files?
12. Does a mark without a letter, after a space or at the start of a run with another colour, get a dotted circle?
