# 63. Chinese, Japanese and Korean
Lines of Asian text: where they break, how punctuation shrinks and hangs, room beside Latin, vertical writing, ruby. The page's character and line grid is 45; turned cells 38; list numbers [27](27-numbering.md).

## Settings
**Paragraph** (direct, style, defaults, table style; on if absent unless said):
- `w:kinsoku`: signs that can't start or end a line. `w:overflowPunct`: signs may hang in the margin; beats `w:kinsoku`.
- `w:topLinePunct`: squeeze a sign at the line's start; off if absent.
- `w:wordWrap`: whole Latin words; off allows breaks anywhere. For Korean: words or syllables.
- `w:autoSpaceDE`, `w:autoSpaceDN`: room between Asian letters and Latin, or digits.
- `w:snapToGrid`, `w:adjustRightInd`, `w:leftChars`, `w:startChars`, `w:rightChars`, `w:endChars`, `w:firstLineChars`, `w:hangingChars` (18). `w:textAlignment` (20). `w:jc` `distribute`.

**Document:**
- `w:characterSpacingControl`: `doNotCompress` (797 files), `compressPunctuation` (80), `compressPunctuationAndJapaneseKana`.
- `w:noLineBreaksBefore`, `w:noLineBreaksAfter` with `w:lang` and `w:val`, up to 100 and 50 characters. `w:strictFirstAndLastChars`: also small kana, for Japanese.
- `w:noPunctuationKerning`.
- Old options: `w:useFELayout`, `w:balanceSingleByteDoubleByteWidth`, `w:doNotLeaveBackslashAlone`, `w:spaceForUL`, `w:lineWrapLikeWord6`, `w:autoSpaceLikeWord95`, `w:useWord97LineBreakRules`, `w:doNotWrapTextWithPunct`, `w:doNotUseEastAsianBreakRules`, `w:useAltKinsokuLineBreakRules`, `w:displayHangulFixedWidth`.

**Run:**
- Font `w:rFonts` `w:eastAsia`, `w:hint` `eastAsia`, `default`, `cs`; language `w:lang` `w:eastAsia`: `zh-CN` (33 files), `ja-JP` (23), `zh-TW` (22), `zh-HK`, `zh-SG`, `zh-MO`, `ko-KR`.
- **Emphasis marks** `w:em` (4 of 613 files): `none`, `dot`, `comma`, `circle`, `underDot`.
- **Two lines in one, sideways text** `w:eastAsianLayout`: `w:id`, `w:combine`, `w:combineBrackets` `none`, `round`, `square`, `angle`, `curly`, `w:vert`, `w:vertCompress` (Microsoft: ignored). `w:fitText` beats it.
- **Ruby** `w:ruby` (0.2%): `w:rubyPr` with `w:rubyAlign` `center`, `distributeLetter`, `distributeSpace`, `left`, `right`, `rightVertical`; `w:hps` and `w:hpsBaseText` half points, `w:hpsRaise`, `w:lid`, `w:dirty`; `w:rt`, `w:rubyBase`, which may hold `w:r`, `w:fldSimple` (`w:instr`, `w:fldLock`, `w:dirty`), `w:hyperlink` (`w:tgtFrame`, `w:tooltip`, `w:docLocation`, `w:history`, `w:anchor`, `r:id`), `w:sdt` with `w:sdtContent`, `w:customXml`.
- `w:fitText`, `w:w` (10).

**Vertical writing** `w:textDirection` on section, cell and frame: `lrTb`, `tbRl`, `btLr`, `lrTbV`, `tbLrV`, `tbRlV`, `tb`, `rl`, `lr`, `tbV`, `rlV`, `lrV`.

## Not in the file
- **Lists of signs** that can't start or end a line, by language: the standard's, Microsoft's (also Korean), the other set of `w:useAltKinsokuLineBreakRules`, and the strict one. Signs that may hang, by language (Microsoft's list).
- Order of remedies: squeeze, hang, pull in, push out, stretch. How much each sign gives, on which side; pairs of signs; the centre marks of Traditional Chinese.
- Room beside Latin: a quarter em, where it goes at line ends, runs, signs and no-break spaces.
- Sharing in justified and distributed lines: between all letters. Dashes and ellipses that stay together (—— ……).
- Extra height of Asian fonts, `@` fonts, `vert`, `vrt2`, `halt`, `palt`, `vpal`; half-width and full-width forms; U+3000; ideographs beyond FFFF, variation selectors, unified letters by language; Hangul from jamo; old Hangul.
- Vertical: which signs turn, stand or move; Latin lying; digits upright; underline's side.
- Traditional tools made with fields: enclosed characters, combined characters (`EQ`).
- Installed Asian languages in Office and Windows' language.

## Where it can be set
Given above. Signs for lines can also come from the program's own list ("Standard", "Strict", "Custom").

## Works together with
Mode (2): squeezing and hanging differ before 15. Grid (45), alignment (17), line breaks (15), fonts and hints (5), kerning (6), letter spacing and width (10), line spacing (20), lists, tabs, cells, text boxes, hyphenation of Latin words, footnotes, ruby in contents lists.

18 indents counted in characters. 62 the Asian hint on these letters, room beside Asian text. Also 04, 08, 11, 12, 26, 38, 39, 50, 57, 58, 66, 67, 68, 73, 74, as their entries say.

## Extremes
A line of only signs; 20 opening brackets; a column one letter wide; a hanging sign at the paper's edge; ruby longer than its base, over a line's end, and in exact lines; two-in-one with an odd count, over 2 lines; `w:vert` of 1 and 20 letters, in horizontal text; marks on spaces and Latin; three languages in a line; Asian text with no Asian font; letter spacing of −5 pt; all these in vertical pages.

## Questions for step 2
1. Which signs can't start or end a line, may hang, and can shrink, for each language, each setting and mode?
2. In what order are squeezing, hanging and moving used, and to what limit?
3. How much room does each sign lose alone, in pairs, at start and end of a line, for each font?
4. What decides the language of a sign: run, font, default, neighbour?
5. Where and how wide is the room beside Latin and digits, for all signs and symbols, in the middle, at line ends, run ends and fields?
6. How are justified and distributed lines stretched, in mixed text too?
7. Korean: breaks with `w:wordWrap` on and off, signs, widths, `w:displayHangulFixedWidth`?
8. How do size, place and line height of ruby follow from its settings, and can it break over lines? Does ruby longer than its base widen it or reach over the neighbours, also at a line's start and end, for each `w:rubyAlign`?
9. Vertical writing: which letters turn in which font, and where are baseline, underline and marks?
10. What does `w:lang` change in glyphs, and which font does a missing letter get?
11. Does each old option work, in which mode?
12. Which of two lists counts when custom, strict and alternate signs are all set?
13. What do `w:topLinePunct` and `compressPunctuationAndJapaneseKana` squeeze?
14. Are the results different with Japanese or Chinese Office or Windows?
15. Emphasis marks: which sign, how large and how far from the letter, by `w:em`, language, font and direction? Do spaces, punctuation and Latin get one, and does the line get taller?
16. Two lines in one: size of the small lines, how an odd count is split, the brackets, width and line height? And which runs with the same `w:id` go together?
17. Sideways text (`w:vert`): size, width and place, in horizontal and vertical text?
