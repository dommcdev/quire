# 47. Footnotes and endnotes
Notes, their numbers, the line above them, where they stand and how they split over pages. The list of number formats below also serves 27 and [58](58-page-numbers-dates-fields.md).

## Settings
Shared types: `w:CT_FtnEdn/` (`w:type`, `w:id`), `w:CT_FtnEdnSepRef/` (`w:id`), `w:CT_FtnEdnRef/` (`w:customMarkFollows`, `w:id`).
- **Note parts**, `w:footnotes`, `w:endnotes`; footnotes in 4.3% of documents, endnotes 0.2%.
- **One note**, `w:footnote`, `w:endnote`: `w:id` −2147483648 to 32767; `w:type` `normal`, `separator`, `continuationSeparator`, `continuationNotice` (absent: normal).
- **Reference in the text**, `w:footnoteReference`, `w:endnoteReference`: `w:id`, and `w:customMarkFollows` (on: the next text is the mark, and the note isn't counted). Ignored in comments and text boxes; also not for headers and footers.
- **The number inside the note**, `w:footnoteRef`, `w:endnoteRef`. Can be absent, or stand anywhere.
- **Lines above the notes**, `w:separator` (short line) and `w:continuationSeparator` (long line), inside notes of those types; either may be replaced by any text or emptied. The **continuation notice** is text under notes that go on.
- **Settings**, `w:footnotePr`, `w:endnotePr`, in the document settings and in a section:
  - **Where**, `w:pos`: footnotes `pageBottom`, `beneathText`, `sectEnd` (treated as beneath text by Word), `docEnd` (only valid for endnotes); endnotes `sectEnd`, `docEnd`. Absent: page bottom, document end. Microsoft: for footnotes Word reads it from the section only. Our notes say endnotes read it from the document only.
  - **Number format**, `w:numFmt` `w:val`, `w:format`. Absent: `decimal` for footnotes, `lowerRoman` for endnotes. `bullet` becomes decimal.
  - **Start at**, `w:numStart` 0 to 65535. Absent: 1.
  - **Restart**, `w:numRestart`: `continuous`, `eachSect`, `eachPage` (footnotes only). Absent: continuous.
  - **Which separators**, `w:footnote`, `w:endnote` with `w:id` in the document settings.
- **No endnotes here**, `w:noEndnote` in a section: they wait for the next section ("Suppress endnotes").
- **Columns of the note area**, `w15:footnoteColumns` in a section: absent or 0: as many as the page. Word's dialog offers Match section layout, 1, 2, 3, 4.
- **Number formats**, `w:ST_NumberFormat`, and what Microsoft says Word does:
  - Numbers: `decimal`, `decimalZero` (01), `decimalFullWidth`, `decimalFullWidth2`, `decimalHalfWidth`, `decimalEnclosedCircle`, `decimalEnclosedCircleChinese` (circled to 10, then plain), `decimalEnclosedFullstop`, `decimalEnclosedParen`, `numberInDash` (- 1 -), `hex` (nothing after 65535), `ordinal`, `cardinalText`, `ordinalText` (by language, nothing after 999,999), `bahtText`, `dollarText` (both print as decimal).
  - Letters and signs: `upperRoman`, `lowerRoman`, `upperLetter`, `lowerLetter` (AA after Z), `russianUpper`, `russianLower`, `chicago` (* † ‡ §, nothing after 116), `none`, `bullet`.
  - Chinese: `ideographDigital`, `ideographEnclosedCircle` (in parentheses), `ideographTraditional`, `ideographZodiac`, `ideographZodiacTraditional`, `ideographLegalTraditional`, `chineseCounting`, `chineseCountingThousand`, `chineseLegalSimplified`, `taiwaneseCounting`, `taiwaneseCountingThousand`, `taiwaneseDigital`.
  - Japanese: `japaneseCounting`, `japaneseLegal`, `japaneseDigitalTenThousand` (nothing after 9999), `aiueo`, `aiueoFullWidth` (start again after 46), `iroha`, `irohaFullWidth`.
  - Korean: `koreanDigital`, `koreanDigital2`, `koreanCounting`, `koreanLegal` (nothing after 9,999,999), `ganada`, `chosung` (start again after 14).
  - Others: `hebrew1`, `hebrew2`, `arabicAlpha`, `arabicAbjad` (with an invisible joiner blocker in front), `hindiVowels` and `hindiConsonants` (swapped in Word), `hindiNumbers`, `hindiCounting`, `thaiLetters`, `thaiNumbers`, `thaiCounting`, `vietnameseCounting`.
  - `custom`: pattern in `w:format`, such as `001, 002, 003`; read only with `custom`.
- Dialog: Footnote and Endnote: Location (Bottom of page, Below text; End of section, End of document), Columns, Number format, Custom mark, Symbol, Start at, Numbering (Continuous, Restart each section, Restart each page), Apply to.

## Not in the file
- How much of a note fits on the page of its reference, when the line moves instead, and how a note splits.
- The separator's length and thickness, and the paragraph it stands in (document defaults).
- Which separator stands over a note that goes on: differs by mode (our notes).
- Smallest body text on a page; largest part notes may take.
- Order when several sections share a page; endnotes after the last text, and their separator.
- Numbers count printed references: hidden or deleted ones may not.

## Where it can be set
Document settings and sections. Look comes from the styles "footnote text", "footnote reference", "endnote text", "endnote reference", else from direct settings.

## Works together with
- [40](40-sections-breaks.md) shared pages; `w:type` continuous. [42](42-columns.md) note columns. [41](41-headers-footers.md) footers above which notes stand. [46](46-page-vertical-alignment.md). [45](45-line-grid.md). [35](35-tables-across-pages.md) references in cells, header rows. [37](37-floating-tables.md), 24, 49, 50 objects near the bottom and inside notes. 20, 21, 23 spacing and keeping together in notes. 8 raised marks. [43](43-page-borders-background.md). [44](44-line-numbers.md). [58](58-page-numbers-dates-fields.md), [59](59-contents-references-captions-indexes.md) `NOTEREF`, `FTNREF`. [61](61-tracked-changes-comments.md). 64.
- 2, 3: `footnoteLayoutLikeWW8` (6%), `uiCompat97To2003`, `layoutTableRowsApart`, modes.
- 48 a picture taller than the room for notes. Also 14, 16, 25, 29, 39, 55, 63, 66, 70, 71, 74, as their entries say.

## Extremes
- Reference on the last line; ten notes on one line; one note longer than a page, than three pages; notes longer than the text; note with a table, a picture taller than the page, an equation, a list.
- Empty note; note without number or style; reference to a missing ID; two references to one note; a note no one refers to; ID out of range.
- Separator emptied, replaced by 3 paragraphs or a picture, missing from the file; notices of several lines.
- Custom marks of 1 and 10 letters or a symbol; number 0, 100, 65535 in every format.
- References in cells, repeated header rows, text boxes, headers, headings copied to contents, deleted or hidden text, balanced columns.
- 1, 2, 3, 4 and 45 note columns. Modes 15 to 11.

## Questions for step 2
1. When does a line move with its reference and when does the note split, for one and several notes, in each mode?
2. How small may the first part of a split note be, and how does widow control act in it?
3. Which separator, notice and spacing stand over and under split notes in each mode?
4. Where do notes stand for `beneathText` and `sectEnd`, on full and short pages and with columns?
5. Which settings are read from the section and which from the document, for both kinds of notes?
6. How do notes of two sections on a page combine: number, format, columns, separators? Which section's width, direction and columns does a note get that goes on in the next section?
7. With several columns, where does each note go, and how is the area evened out?
8. How are references in table rows that split or repeat handled?
9. Do `w:numStart` and `w:numRestart` contradict each other in practice, e.g. each page with start 5?
10. Do numbers of notes print as in lists ([27](27-numbering.md), question 1), for 0 and up to each limit?
11. Are `custom` patterns the ones of [27](27-numbering.md), question 10, and what does an unknown one print?
12. How do vertical alignment and a grid treat notes?
13. Where do endnotes start after a table, a floating object, in columns, or with `w:noEndnote` in the last section?
14. What prints for a missing note, missing separator, unused note?
15. What does `footnoteLayoutLikeWW8` change, above all on pages with a continuous section break, with columns and with notes that split?
16. Is a mark's own space or font kept when numbers are superscript by style, direct, or both?
17. What do `w:separator`, `w:continuationSeparator` and `w:footnoteRef` print where they don't belong: in the body, a header, an ordinary note?
18. On which side does the separator stand in right-to-left sections and notes?
