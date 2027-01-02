# 14. Symbols, special characters and hidden text
Characters with a place or meaning of their own, and text that isn't shown. Fonts' choice: [05](05-fonts.md). Tabs: [19](19-tabs.md). Line breaks: [15](15-line-breaks.md). Fields' characters: 58.

## Settings
- **Symbol** `w:sym` (symbols of any kind: 31% of documents): `w:font` up to 31 characters, `w:char` four hex digits, usually F000 to F0FF. `w16se:symEx` with `w16se:font` and `w16se:char` for characters above FFFF.
- **Text** `w:t` with `xml:space` `preserve` or `default` (spaces at the ends may go).
- **Hyphens** `w:noBreakHyphen` (0.4%), `w:softHyphen` (3%), and U+2011, U+00AD typed as text. **Breaks** `w:br` with `w:type`, `w:cr`, **tab** `w:tab`; the same as characters U+000A, U+000D, U+0009 in `w:t`. U+000B and U+000C stand only in old files, since XML forbids them.
- **Hidden** `w:vanish` (0.6%), a toggle, `w:val` on or off like the next ones; `w:webHidden` only in web view, yet contents lists carry it; `w:specVanish` a paragraph mark that's always hidden, only together with `w:vanish`: the next paragraph runs on in the line (style separator; 6 of 613 files).
- **Collapsed heading** `w15:collapsed`: text below the heading is folded away when the file opens.
- **View the file opens in** `w:view`: `none`, `print`, `outline`, `masterPages`, `normal`, `web`. Word prints an outline as it's folded on screen; for the others no effect is known.
- **Backslash as yen** `w:doNotLeaveBackslashAlone` (103 files).

## Not in the file
- Spaces: U+0020, U+00A0 (30%), U+2000 to U+200A, U+202F, U+205F, U+3000: width from font or rule, stretching in justified lines, underlining, line breaks.
- Without width: U+200B to U+200F, U+2028, U+2029, U+202A to U+202E, U+2060 to U+2069, U+FEFF, U+FFF9 to U+FFFB, U+034F, variation selectors. Shown as nothing, a space or a box?
- Control characters and unpaired surrogates (old files only, XML forbids them), unassigned and private codes (2% of documents): box, blank, or a symbol font's letter. Codes F020 to F0FF in Symbol, Wingdings, Webdings and other symbol fonts, and 20 to FF in those fonts.
- Hyphens and dashes: U+002D, U+2010, U+2011 (from which font), U+2012, U+2013, U+2014, U+2015, U+2212.
- Option "Print hidden text" of the program: off in the reference. Typing help (smart quotes, (c) to ©) has changed the text before the file is saved.
- Equation-field tricks used as characters: overstrike, enclosed characters (`EQ \o`, `\x`), 58 and 63.

## Where it can be set
Characters anywhere in text, in `w:lvlText` and fields. `w:vanish` direct, in styles, table styles, defaults, numbering levels and on paragraph marks.

## Works together with
Hidden text joins with kerning, cuts of text, numbering (does a hidden item count?), contents and page references, tables (rows with only hidden text), notes and objects anchored in it. Symbols with bold, small capitals, spacing, width, superscript, line height, right-to-left; hints and languages.

48 does a hidden picture keep room. Also 15, 16, 21, 23, 26, 38, 40, 44, 58, 60, 66, 74, as their entries say.

## Extremes
A paragraph, its mark, a row, a page, a section's end or the last paragraph hidden; hidden text holding a page break, a note or a picture; a symbol without font, with a missing font or an ordinary one; a code outside F000; 1,000 spaces; emoji made of several characters (family, skin tone, flag, keycap), also with letter spacing and at a line's end; only no-break spaces; text with every code that XML allows up to FFFF; one that it forbids.

## Questions for step 2
1. For each special character above, in each font: width, mark drawn, break allowed, stretched or not?
2. How do `w:sym` and `w16se:symEx` choose font, size and fallback, and is the same code typed as text different?
3. Which characters become an empty box, which vanish, and from which font is the box?
4. Does U+2011 look like `w:noBreakHyphen`, and U+00AD like `w:softHyphen`?
5. What happens to spaces without `xml:space`, and to U+000A, U+0009 and others in `w:t`?
6. What does a hidden mark join: spacing, borders, style, numbering of which paragraph? And `w:specVanish`?
7. Is a hidden paragraph's space, number or border left? And a row's, cell's or note's?
8. Does `w:webHidden` change print? Is text under `w15:collapsed` printed and counted?
9. For which fonts, languages and installed languages does `\` print as ¥, with and without `w:doNotLeaveBackslashAlone`?
10. When do no-break spaces stretch? Earlier notes found documents both ways.
11. Does `w:view` change the PDF, `outline` above all?
