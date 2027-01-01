# 44. Line numbers
Numbers in the margin beside each line.

## Settings
- **Line numbering**, `w:lnNumType` in a section (0.3%):
  - `w:countBy` 1 to 100: print every nth number. Absent: no numbering at all.
  - `w:start` 0 to 32767: how many numbers are skipped, so 3 begins with 4. Absent: 0.
  - `w:distance` in twips: gap to the text. Absent or 0: automatic.
  - `w:restart`: `newPage`, `newSection`, `continuous`. Absent: new page.
- **Leave out a paragraph**, `w:suppressLineNumbers`: on, off; in paragraphs and paragraph styles.
- Dialog: Start at, From text (Auto), Count by, Restart each page, Restart each section, Continuous.

## Not in the file
- Font and size: the style "Line Number", else the default text.
- The automatic gap; right alignment of numbers; baseline.
- Which lines count: our notes and Word's own help say not tables, notes, headers, footers, text boxes, frames.
- Rounding of the position to printer dots.

## Where it can be set
Per section; leaving out per paragraph or style.

## Works together with
- [39](39-paper-margins.md) margins, gutter, turned text. [40](40-sections-breaks.md) restart. [42](42-columns.md) a number beside every column. [35](35-tables-across-pages.md), 49, [47](47-notes.md) lines not counted. [45](45-line-grid.md). 14 hidden text. 25 the style. 64 side in right-to-left sections. 50 lines cut in two by an object. [61](61-tracked-changes-comments.md) balloons and change bars in the same margin.
- 43 both stand in the margin. 46 numbers move with their lines. Also 18, 20, 21, 24, 41, as their entries say.

## Extremes
- `w:countBy` 0, 1, 5, 100, 101; only other attributes; start 0, 1, 32767; numbers past 9999; distance wider than the margin.
- Empty lines, lines with only a picture, break or equation; line in two parts round an object; paragraph with exact spacing; drop cap; ruby; lines beside frames.
- Several sections on a page with different settings; columns narrower gap than the number.

## Questions for step 2
1. What is the automatic gap, for one and several columns?
2. Which lines count, for every kind of content and place?
3. Do left-out paragraphs still count?
4. Where does the number stand when a line has several sizes or raised text?
5. How do `w:start` and each restart act with continuous sections on a page?
6. On which side are numbers in right-to-left and turned sections, with mirrored margins?
7. What prints when the number doesn't fit in the margin or the column gap?
8. Where do properties of the number come from: style, document defaults, the line's own paragraph?
9. Does Word ignore values out of range, cut them to the limit, or refuse the file?
10. Do lines of deleted text count, with and without markup?
11. Do numbers follow the "Numeral" option, as Arabic digits do in text?
