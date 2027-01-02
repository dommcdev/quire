# 01. Units and rounding
The units Word calculates in, when it rounds, and what decides the printer grid. Widths and heights of fonts are in [04](04-font-measurements.md), letter positions in [06](06-letter-positions.md), colours in [11](11-lines-and-colour.md).

## Settings
Nothing in the file sets a unit, but the file's units decide what gets rounded:
- Twentieths of a point (twips, 1/1440 inch): `w:ind`, `w:spacing`, tabs, page, tables, letter spacing. Strict files (`w:conformance` `strict`, not `transitional`) may write the same with a unit: `mm`, `cm`, `in`, `pt`, `pc`, `pi` (ST_UniversalMeasure), with decimals.
- Half points: `w:sz`, `w:szCs`, `w:position`, `w:kern`, `w:hps`. Eighths of a point: border `w:sz`. Whole points: border `w:space`. 240ths of a line: `w:line` with `auto`. Hundredths of a line or letter: `w:beforeLines`, `w:leftChars` and their kind. 1/4096 point: the grid's `w:charSpace`. Percent, fiftieths of a percent or `%`: `w:w` of text and tables. EMU (1/12700 pt) and 1/60000 degree: drawings.
- **Use printer metrics** `w:usePrinterMetrics` (8 files): lay out with the printer's own widths. In newer modes Word lays out the same for every printer, as the standard says.

## Not in the file
- The layout unit, the printer's dots (1/600 inch here), the PDF's numbers and the page scale (5 times h/(h − 4) in earlier notes), and the order in which they are rounded. Half-way cases, and 32-bit numbers.
- Rounding of a single value, or of a sum (indents, columns, tables, tabs).
- Environment: printer and its resolution, printable area, paper, driver; no printer at all; Word version; export to PDF "for printing" or "minimum size"; PDF/A; Windows display scale; the option "Optimize character positioning for layout rather than readability"; "Scale content for A4 or 8.5 × 11" paper.
- The values that the program itself writes back (12.5 mm becomes 709 twips) and that it reads from a file with decimals or units.

## Where it can be set
`w:usePrinterMetrics` in `w:compat`. The rest comes from the program and the machine.

## Works together with
Every area. First of all 04, 06, 17, 18, 20, 28, 39 and 49.
- Also 74, as their entries say.

## Extremes
Page of 0.1 inch and of 22 inches; text below and right of 1,000 pt (fewer decimals in the PDF); values of 0, 1 and 31680 twips, negative ones, one above the limit, above 32767 and above 2^31; a file with decimals where whole numbers belong; units in a file that isn't strict; hundreds of lines whose heights end on a half; page sizes that no printer has.

## Questions for step 2
1. In which unit does Word keep each kind of value, and where does it round: on reading, adding up or printing?
2. Is the page scale the same formula for every paper size, in both directions and on turned pages?
3. Which way do exact halves go, for positive and negative values, in each place?
4. Does the layout change with printer, resolution, or without a printer? With `w:usePrinterMetrics` on and off, in each mode?
5. How are `mm`, `cm`, `in`, `pt`, `pc`, `pi` and decimals turned into twips and half points?
6. What does a number too large, negative, empty or with letters do: limit, default, or a file that won't open?
7. How does the PDF write numbers, and is that the same in both PDF qualities and in PDF/A?
8. Does "Optimize character positioning for layout" change print or PDF, or only the screen?
9. Is anything worked out in 32-bit numbers, so that results change far down a page?
10. Does a page come out the same each time: opened, edited into that state, printed twice, after other documents, with the page further down laid out first?
