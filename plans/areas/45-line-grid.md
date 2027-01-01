# 45. Line grid
Snapping lines, and East Asian letters, to a grid on the page. Normal line spacing is 20; East Asian spacing 63.

## Settings
Shared types: `w:CT_TwipsMeasure/`, `w:CT_UnsignedInt7/` (both `w:val`).
- **Grid of a section**, `w:docGrid`:
  - `w:type`: `default` (no grid), `lines`, `linesAndChars`, `snapToChars`; a grid is on in 7% of documents. Absent: none.
  - `w:linePitch`: twips from line to line. Often written without a type, then without effect in earlier notes, also on spacing in lines. Absent: to measure.
  - `w:charSpace`: letter pitch minus the Normal style's size, in 1/4096 pt; may be negative. Absent: 0.
- **Follow the grid**, `w:snapToGrid`, on paragraph, run and style: on, off. Absent: on.
- **Adjust the right indent to the grid**, `w:adjustRightInd`, paragraph and style: on, off. Absent: on.
- **Drawing grid** (for placing shapes): `w:drawingGridHorizontalSpacing`, `w:drawingGridVerticalSpacing` (twips), `w:drawingGridHorizontalOrigin`, `w:drawingGridVerticalOrigin`, `w:displayHorizontalDrawingGridEvery`, `w:displayVerticalDrawingGridEvery` (0 to 127), `w:doNotUseMarginsForDrawingGridOrigin` (measured from the page's corner). They show on screen and guide the mouse; whether they ever move a printed thing is to be checked.
- Dialog: Document Grid: No grid, Specify line grid only, Specify line and character grid, Text snaps to character grid; characters per line, pitch, lines per page, pitch; Font.

## Not in the file
- How a line higher than the pitch takes two or more units, and where the text stands inside.
- Where the grid starts: top margin, pushed header, section start, column top.
- `snapToChars`: an East Asian letter is centred in one unit; Latin stretches are centred over as many units as needed; complex scripts stand left in theirs (Microsoft's note).
- Rounding of pitches.
- Fonts with large line gaps (Japanese, Chinese defaults) take two grid lines.

## Where it can be set
Grid per section; following it per paragraph, run, style, document defaults.

## Works together with
- 20 exact, at least and multiple spacing; 21 spacing in lines (`beforeLines`, `afterLines`); 18 indents in characters; 10 letter spacing, 63 autospace and punctuation; 5 fonts; 15 breaks. [29](29-row-heights.md), [28](28-table-widths.md) cells. [41](41-headers-footers.md), [47](47-notes.md), 55: do they follow the grid. [39](39-paper-margins.md) turned text. [42](42-columns.md). [44](44-line-numbers.md). 48 and 66: pictures and equations in lines.
- 3: `adjustLineHeightInTable`, `doNotSnapToGridInCell`, `doNotWrapTextWithPunct`, `doNotUseEastAsianBreakRules`, `ulTrailSpace`, `balanceSingleByteDoubleByteWidth`. 2: modes.
- Also 04, 07, 08, 17, 22, 23, 35, 36, 38, 40, 46, 50, as their entries say.

## Extremes
- Pitch 0, 1, smaller than the text, larger than the page; negative `w:charSpace` larger than a letter; a type without pitch; Latin-only documents with a grid.
- Lines of exact height, of several sizes, with pictures, ruby, equations, raised text, empty lines, 72 pt in an 18 pt grid.
- Snap on in the paragraph and off in the run, and the other way round.
- Table, text box, note, header, frame; section starting mid-page.

## Questions for step 2
1. For each spacing rule and size, how many grid lines does a line take, and where is its baseline?
2. Is space before and after snapped too?
3. From where is the grid counted, and does it restart after a table, a picture, a break, in a column?
4. How are letters set under `linesAndChars`: added to each letter, to East Asian only, to spaces, to punctuation?
5. How do Latin words, digits, tabs and punctuation take units under `snapToChars`?
6. Which size is the base of `w:charSpace` when Normal has none?
7. → [18](18-indents.md), question 5.
8. Does a grid act in cells, notes, headers, text boxes, per mode and option?
9. What does a grid with no pitch do?
10. Does line spacing in "multiple" multiply the pitch?
11. Do any drawing-grid settings change print?
