# 62. Cyrillic and Greek
What differs from English text in other left-to-right scripts that are written like it: Cyrillic (10% of documents), Greek (1%), accented Latin (49%), Vietnamese, Armenian, Georgian. Everything else is as in areas 4 to 27.

## Settings
- **Language** `w:lang` `w:val`: a tag such as `ru-RU` (78 files), `de-DE` (75), `it-IT` (68), `fr-FR` (65), `pl-PL` (40), `el-GR`, `uk-UA`, `bg-BG` (14), `sr-Cyrl-RS`, `vi-VN`, `tr-TR`, or `x-none`, `none`, a hex number.
- **Which font** `w:rFonts`: these letters use `w:hAnsi`, or `w:eastAsia` with `w:hint` `eastAsia`; `default` and `cs` change nothing. Microsoft's table is in [05](05-fonts.md).
- Alphabets as list numbers: `russianLower`, `russianUpper`, `vietnameseCounting`, Greek, Turkish and Bulgarian by `custom` (27).

## Not in the file
- **Fallback** when the font lacks the letters, all of them or a few: ї, ґ, ў, Ә, Ѣ, polytonic Greek, ş and ș.
- **Forms by language** (`locl`): Bulgarian, Serbian and Macedonian italic letters, Romanian comma, Dutch ij, Polish accents, Catalan l·l.
- **Composed or apart:** и + U+0306 or й; Vietnamese with two marks; marks placed by the font or by Word; stress marks over Cyrillic vowels.
- Hinted widths and old `kern` tables outside ASCII. Ligatures by language (no fi in Turkish).
- Capitals: Greek accents, final ς, Turkish i (9). Hyphenation by language (16). Breaks: French spaces, « », „ “, Spanish ¿ ¡, Greek ·, Cyrillic dashes (15). Ordinals (1º, 1er) and words for numbers (27).
- Sorting, decimal sign and dates: fields (58), 19.

## Where it can be set
`w:lang` and `w:rFonts`: run, styles, defaults, table style, numbering level, paragraph mark.

## Works together with
Fonts (5, 4), kerning between languages (6), capitals (9), hyphenation (16), old code pages in .doc files (70), symbol fonts with Cyrillic typed in them.

Also 14, 15, 63, as their entries say.

## Extremes
Each letter of U+00A1 to U+058F, U+10A0 to U+10FF, U+1C80 to U+1CBF and U+1E00 to U+1FFF, U+2C60 to U+2DFF, U+A640 to U+A7FF in fonts with and without it; Latin and Cyrillic look-alikes mixed in a word; three marks on a letter; a wrong, unknown or empty language; `w:hint` `eastAsia` without any Asian text.

## Questions for step 2
1. Are widths, kerning and placing the same as for ASCII, letter by letter, in all common fonts?
2. What does a missing letter get, and does the rest of the word change font too?
3. Does `w:lang` change letter forms, kerning or ligatures?
4. Are composed letters and separate marks the same in width, form and breaks?
5. What does the Asian hint do to quotation marks, dashes and ellipses in these texts? They are the most common case.
6. Which letters follow a language in capitals and small capitals?
7. Do line breaks differ by `w:lang`, at « », „ “, ¿ ¡, Greek · and ;, French spaces before `;:!?`, and dashes?
