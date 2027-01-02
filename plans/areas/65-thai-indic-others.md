# 65. Thai, Indic and others
Scripts that need shaping or dictionaries for line breaks and read left to right: Thai (0.3% of documents), Lao, Khmer, Burmese, Tibetan, Devanagari and the other Indic scripts (0.1%), Sinhala; also Ethiopic, Mongolian, Cherokee, Canadian syllables, and anything that no other area names. Emoji (0.2%) is in [05](05-fonts.md) and [14](14-symbols.md).

## Settings
- **Complex text** `w:cs`, `w:szCs`, `w:bCs`, `w:iCs`, `w:rFonts` `w:cs`, `w:lang` `w:bidi`: `th-TH` (3 files), `hi-IN`, `bn-IN`, `ta-IN`, `te-IN`, `mr-IN`, `lo-LA`, `km-KH`, `my-MM`.
- **Thai distributed** `w:jc` `thaiDistribute` (2 files).
- **Ethiopic breaks** `w:applyBreakingRules` `w:val` (7 files): Microsoft says the standard has on and off swapped.
- List numbers: `thaiLetters`, `thaiNumbers`, `thaiCounting`, `bahtText`, `hindiVowels`, `hindiConsonants`, `hindiNumbers`, `hindiCounting` (27).

## Not in the file
- **Line breaks by dictionary:** Thai, Lao, Khmer, Burmese have no spaces. Which word list does Word use, and for unknown words? U+200B as a hint. Tibetan after U+0F0B; Ethiopic U+1361 to U+1368; Indic between clusters; dandas.
- **Shaping:** reordered vowels, half forms, conjuncts, reph, split vowels, stacked marks; features `akhn`, `rphf`, `half`, `pres`, `abvs`, `blws`, `psts`, `dist`, `ccmp`, `mark`, `mkmk`; old and new Indic rules (`deva`, `dev2`); dotted circle under a mark alone.
- **Font:** these scripts often come without `w:cs` on the run: which font then? Fallback (Leelawadee, Nirmala, Mangal, Cordia, Angsana), and tall lines that come with it.
- Local digits by option and language (64). Number of letters for one cursor step has no effect on print.
- Distributed Thai: room between clusters, marks stay.
- Mongolian is vertical; likely without support.

## Where it can be set
Run, styles, defaults, table style, numbering level, paragraph mark; `w:jc` on paragraphs and their styles.

## Works together with
Line height: tall fonts and stacked marks (4, 20), exact lines that cut marks, justified lines (17), letter spacing, which may break clusters (10), underline through low marks (11), simulated bold and italic (7), line-breaking beside objects, hyphenation (none?), fitting in cells (28), old files with special Thai fonts.

Also 05, 06, 73, as their entries say.

## Extremes
A page of Thai without a space; a word longer than the line; a mark at a run's start, after a space or a digit; clusters of six characters; clusters split by a change of colour, font or field; a break inside a conjunct; each code of these blocks in a font that lacks it; letters beyond FFFF.

## Questions for step 2
1. Where does Thai, Lao, Khmer, Burmese and Tibetan text break, with and without U+200B? Is a dictionary of Windows or Office used, and can it be matched?
2. Where may Indic text break, and how is a too long word cut?
3. Which font, size and style does each script use, with and without `w:cs`?
4. Are glyphs and places the same as an ordinary OpenType shaper's, for each script? Above all Thai am with tone marks, vowels before or around the letter, reph, and U+200C and U+200D.
5. Are widths hinted and rounded as for Latin?
6. How does `thaiDistribute` share room, compared with `distribute` and `both`?
7. What do letter spacing, width, runs' edges and effects do to clusters?
8. What does `w:applyBreakingRules` do on and off, and does Word turn it on alone?
9. Which scripts aren't supported and print as boxes or unshaped?
