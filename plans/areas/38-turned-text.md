# 38. Turned text in cells
Cell text that runs up, down or from right to left. Turned text in shapes is 55, of a whole page [39](39-paper-margins.md), horizontal-in-vertical 63.

## Settings
- **Text direction**, `w:textDirection` `w:val` in `w:tcPr` (1%):
  - `lrTb` (also `tb`): normal. Absent: this, not the section's direction.
  - `tbRl` (also `rl`): lines run down, the next one to the left.
  - `btLr` (also `lr`): lines run up, the next one to the right.
  - `lrTbV` (also `tbV`): normal, East Asian letters turned 270°.
  - `tbRlV` (also `rlV`), `tbLrV` (also `lrV`): lines run down, all letters turned 90°. The next line stands to the right, by Microsoft's note; the standard says to the left for `tbRlV`.
- Dialog: three directions, five with East Asian languages on.

## Not in the file
- The line length is then the row's height, which depends on the other cells; which comes first.
- Which margins, borders, alignments and indents turn with the text.
- How East Asian letters, punctuation, Latin words and digits stand in each direction; fonts with vertical shapes.
- Height of a row that has only turned cells and no height of its own.

## Where it can be set
Direct on the cell only; not in table styles. Section direction doesn't pass into cells.

## Works together with
- [29](29-row-heights.md) row height sets the line length; [28](28-table-widths.md) column width and autofit from stacked lines; [30](30-cell-margins.md) margins, vertical alignment and fit text; [31](31-merged-cells.md) merged-down label cells, the usual case; [35](35-tables-across-pages.md) splitting; [36](36-nested-tables.md); [32](32-table-borders.md).
- 14, 63: vertical letter forms, `w:eastAsianLayout`. 15 to 22: line breaks, alignment, tabs, spacing and borders inside. 16: hyphenation. 48, 49: pictures in turned cells. 64: Arabic in turned cells. [45](45-line-grid.md).
- Also 04, 24, as their entries say.

## Extremes
- Row height automatic, at least, exact, lower than one word; column narrower than one line; long text with several paragraphs; empty turned cell; all cells turned; mixed directions in one row.
- Each direction with Latin, Chinese, Japanese, Korean, Arabic, digits, emoji, underline, superscript, tab, bullet, equation, note reference, field.
- Turned cell over a page cut, in a header row, in a right-to-left table, nested table inside.
- A value written in the old or the new name; an unknown value. Modes 15 to 11, `.doc`.

## Questions for step 2
1. How high does an automatic row become when a cell is turned, and how does text wrap in it?
2. How does autofit measure a turned cell?
3. Where are the baselines: same metrics as level text, or centred, for each script?
4. Which physical side do paragraph alignment, vertical alignment, margins, indents and space before mean?
5. Does each pair of old and new names print the same?
6. What differs between `tbRl`, `tbRlV` and `tbLrV` for Latin and East Asian letters?
7. How do turned cells split over pages, or do they always move?
8. Are inline and floating pictures, nested tables, equations and borders turned too?
9. What does `w:tcFitText` do in a turned cell?
10. Does a line grid apply to turned text?
11. Are letters placed on the same printer dots in turned text as in level text?
