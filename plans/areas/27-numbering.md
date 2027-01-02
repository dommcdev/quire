# 27. Numbering and multilevel lists
Which number a paragraph gets, how it's written, and where it and the text stand. Bullets' signs are [26](26-bullets.md); list fields (`LISTNUM`, `AUTONUM`) 58.

## Settings
- **On the paragraph** `w:numPr`: `w:numId` (0: no list), `w:ilvl` 0 to 8 (255 allowed).
- **List** `w:num` `w:numId` with `w:abstractNumId` and `w:lvlOverride` (`w:ilvl`, `w:startOverride`, a whole `w:lvl`, or both; Microsoft: `w:start` in that `w:lvl` is ignored).
- **Definition** in `w:numbering`: `w:abstractNum` `w:abstractNumId`, `w:nsid` (may join definitions), `w:multiLevelType` `singleLevel`, `multilevel`, `hybridMultilevel`, `w:name`, `w:styleLink`, `w:numStyleLink`, and `w15:restartNumberingAfterBreak` (0 in 325 of 613 files, 1 in none; not in our list of items). Microsoft: 1 starts the numbers again in the next section.
- **Level** `w:lvl` `w:ilvl`:
  - `w:start` 0 or more, upper limit unknown; absent: 0
  - `w:lvlRestart` 0 to 7: 0 never; absent: after any higher level
  - `w:numFmt` `w:val`: `decimal`, `upperRoman`, `lowerRoman`, `upperLetter`, `lowerLetter`, `ordinal`, `cardinalText`, `ordinalText`, `hex`, `chicago`, `ideographDigital`, `japaneseCounting`, `aiueo`, `iroha`, `decimalFullWidth`, `decimalHalfWidth`, `japaneseLegal`, `japaneseDigitalTenThousand`, `decimalEnclosedCircle`, `decimalFullWidth2`, `aiueoFullWidth`, `irohaFullWidth`, `decimalZero`, `bullet`, `ganada`, `chosung`, `decimalEnclosedFullstop`, `decimalEnclosedParen`, `decimalEnclosedCircleChinese`, `ideographEnclosedCircle`, `ideographTraditional`, `ideographZodiac`, `ideographZodiacTraditional`, `taiwaneseCounting`, `ideographLegalTraditional`, `taiwaneseCountingThousand`, `taiwaneseDigital`, `chineseCounting`, `chineseLegalSimplified`, `chineseCountingThousand`, `koreanDigital`, `koreanCounting`, `koreanLegal`, `koreanDigital2`, `vietnameseCounting`, `russianLower`, `russianUpper`, `none`, `numberInDash`, `hebrew1`, `hebrew2`, `arabicAlpha`, `arabicAbjad`, `hindiVowels`, `hindiConsonants`, `hindiNumbers`, `hindiCounting`, `thaiLetters`, `thaiNumbers`, `thaiCounting`, `bahtText`, `dollarText`, `custom`; `w:format` with `custom`. In documents: `bullet` 290, `decimal` 238, `lowerLetter` 60, `upperRoman` 18, `upperLetter` 16, `lowerRoman` 13, `none` 13, `taiwaneseCountingThousand` 4, others 1 or 2. `custom` strings that Word knows: `001, 002, 003, ...` and its longer forms, Turkish, Bulgarian and Greek alphabets in both cases, and one for each named format.
  - `w:lvlText` `w:val` with `%1` to `%9`, 31 characters once filled in; `w:null`. `%` with a deeper level: whole text ignored
  - `w:isLgl`: all levels in decimal digits
  - `w:lvlJc` (`start`, `left`, `center`, `right`, `end`), `w:suff` `tab` (436), `nothing` (14), `space` (1)
  - `w:pStyle`: the paragraph style tied to the level
  - `w:pPr`: only `w:ind`, `w:tabs` with `num` stops and `w:jc` (also `numTab`) count; `w:rPr`: the number's look
  - `w:legacy` with `w:legacySpace`, `w:legacyIndent`: lists from Word 6 and older (10 of 613 files)
  - `w:tentative` on, and `w:tmpl` on the definition: said to matter only in the gallery
- **Old options:** `w:doNotUseIndentAsNumberingTabStop` (305), `w:underlineTabInNumList` (42), `w:useNormalStyleForList` (303).
- **Tracked change** `w:numberingChange` `w:original`, `w:author`, `w:date`, `w:dateUtc`, `w:id`: 61.
- **Captions, pages, notes** use the same number formats: 47, 58, 59.

## Not in the file
- **Counting:** several `w:num` on one definition share a count; restarts; when `w:startOverride` works; levels skipped; order of stories (body, notes, boxes, headers, cells).
- Which paragraphs count: empty, hidden, deleted, in a table row that's hidden, with only a break, folded.
- Spelling of every format and its upper limit, by language for `cardinalText`, `ordinalText`, `ordinal` (st, nd, º, er). Microsoft lists about 30 differences from the standard, such as Hindi letters swapped and `bahtText` as plain digits.
- Place: number aligned at the first line's start; the tab after it goes to which stop; a number too wide.
- Number's look: paragraph mark first, then level. Line height: rise of the number counts, its fall doesn't, in earlier notes.

## Where it can be set
Direct, paragraph style, numbering style, table style (?), defaults. Order between level, style and paragraph: 18, 25.

## Works together with
Indents (18), tabs (19), alignment (17), line height (20), contextual spacing (21), borders (22), page breaks, text direction (64), Asian digits and the grid (63), headings in contents lists and references (59), tracked changes (61), hidden text and style separators (14), merged and split cells.

Also 02, 15, 24, 25, 26, 28, 34, 35, 37, 40, 50, 55, 58, 60, 70, 71, 72, as their entries say.

## Extremes
Numbers 0, 9, 10, 99, 100, 3999, 4000, 9999, 10000, 32767, 65535, 999999, 2^31; `w:start` absent; levels 0 to 8 in any order; 200 lists; a `w:numId` that doesn't exist, points to nothing or to itself; a definition without levels; all nine numbers in one text; 32 characters; a number wider than the line; centred and right-aligned numbers in an indent of 0; two styles on one level; 10,000 items.

## Questions for step 2
1. What does each of the 63 formats write, for 0 to its limit, in which language and font? What comes after the limit?
2. What's the exact rule for counting, restarting and sharing, with `w15:restartNumberingAfterBreak`, `w:lvlOverride`, skipped levels and lists in other stories?
3. Which paragraphs get no number, and which are skipped but counted?
4. Where do number and text stand, for each alignment, suffix, indent and tab, and when the number is too wide?
5. Which indent wins: level, style, direct, for each attribute, and for `w:numId` 0?
6. Where do font, size, colour, bold, underline, capitals, raised position, hidden and effects of a number come from?
7. Which settings of a level's `w:pPr` and `w:rPr` count besides those Microsoft names?
8. How do `w:numStyleLink`, `w:styleLink`, `w:pStyle` and styles with `w:numPr` find the level? And two definitions with one `w:nsid`? What if `w:numPr` has only `w:ilvl` or only `w:numId`, with and without a list in the style?
9. Where do number and text stand with `w:legacy`, `w:legacySpace` and `w:legacyIndent`?
10. What do `w:isLgl`, `w:format` and broken `w:lvlText` give?
11. Does `w:underlineTabInNumList` or the tab's own formatting show between number and text?
12. Which spaces does a `space` suffix use, from which font?
13. Do `w:multiLevelType`, `w:name`, `w:tmpl`, `w:tentative` or `w:start` left out change counting, indents or looks?
14. What do `w:doNotUseIndentAsNumberingTabStop` and `w:useNormalStyleForList` change, in each mode?
