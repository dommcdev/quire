# 34. Table styles
What a table style gives to the table, its rows, cells and text, and which cells its conditions hit. Style basics, inheritance and theme colours are 25.

## Settings
Shared types: `w:CT_OnOffOnly/`, `w:CT_UnsignedDecimalNumberMax3/`, `w:CT_TblWidthDxaNil/` (all with `w:val` or `w:w`, `w:type`).
- **Style of the table**, `w:tblStyle`: a style's ID, up to 253 characters. Missing or unknown ID: to measure. Absent: the document's default table style (`w:style` with `w:default`), usually `Normal Table`.
- **Default for new tables**, `w:defaultTableStyle` (document settings): only for inserting tables; to check.
- **What the style holds**: `w:tblPr` (indent, alignment, `w:tblBorders`, `w:tblCellMar` with `w:left` and `w:right` as `dxa` or `nil`, cell spacing, shading, band sizes), `w:trPr` (can't split, header row, alignment, spacing), `w:tcPr` (`w:tcBorders`, shading, margins, no wrap, vertical alignment), `w:pPr`, `w:rPr`. 2% of documents have a style that formats text.
- **Conditions**, `w:tblStylePr` `w:type`: `wholeTable` (Word ignores it), `firstRow`, `lastRow`, `firstCol`, `lastCol`, `band1Vert`, `band2Vert`, `band1Horz`, `band2Horz`, `neCell`, `nwCell`, `seCell`, `swCell`.
- **Band sizes**, `w:tblStyleRowBandSize`, `w:tblStyleColBandSize`: 0 to 3; absent or 0: no bands (Microsoft's note; the standard says 1). Only in styles.
- **Which conditions are on**, `w:tblLook`: `w:firstRow`, `w:lastRow`, `w:firstColumn`, `w:lastColumn`, `w:noHBand`, `w:noVBand`, `on` or `off`. The old `w:val` (hex: 0020 first row, 0040 last row, 0080 first column, 0100 last column, 0200 no row bands, 0400 no column bands) is read only when none of the new ones is there. Absent: 04A0. Also in a row exception.
- **Saved conditions**, `w:cnfStyle` on row, cell and paragraph: `w:val` (12 digits), `w:firstRow`, `w:lastRow`, `w:firstColumn`, `w:lastColumn`, `w:oddVBand`, `w:evenVBand`, `w:oddHBand`, `w:evenHBand`, `w:firstRowFirstColumn`, `w:firstRowLastColumn`, `w:lastRowFirstColumn`, `w:lastRowLastColumn`.

## Not in the file
- Order of the conditions: row bands, column bands, first and last column, first and last row, corners; later ones win.
- Where bands start counting (after a header row or first column), and whether repeated or split rows count.
- How style text formatting combines with the document defaults and the Normal style: a value that equals the default is replaced by the table style's.
- Bold, italic and the other toggles switch each other off between levels; Word before 2016 shows them wrongly unless set directly in the table style.

## Where it can be set
Styles with `w:type` table and their base styles; switched on per table and per row exception. `w:tblW`, `w:tblLayout`, `w:bidiVisual`, floating position, row height, cell width, turned text, merges and fit text are not allowed in styles. In conditions, no wrap, margins and vertical alignment hit whole rows.

## Works together with
- [28](28-table-widths.md), [30](30-cell-margins.md), [32](32-table-borders.md), [33](33-cell-shading.md), [35](35-tables-across-pages.md): everything above feeds them. [31](31-merged-cells.md): condition of a merged or uneven cell. [36](36-nested-tables.md): does the outer style reach the inner table. [61](61-tracked-changes-comments.md): inserted and deleted rows in the band count. 64: first column in right-to-left tables. 6, 7, 11, 18, 20, 21: text and paragraph settings coming from the style.
- 2, 3: `overrideTableStyleFontSizeAndJustification`, `differentiateMultirowTableHeaders`, `useWord2002TableStyleRules`, `allowSpaceOfSameStyleInTable`.
- 27 text formatting of a condition on a list's number. Also 25, 49, 72, as their entries say.

## Extremes
- Table of one row, one column, one cell with all conditions on; header row of several rows; only bands of 3 with 1, 2, 4 and 7 rows.
- `w:cnfStyle` that contradicts the real place; `w:tblLook` with both forms disagreeing; style based on a style with other band sizes; a loop of base styles; a style of the wrong type.
- Two tables with the same and with different styles directly after each other.
- Places: header, text box, footnote, nested.

## Questions for step 2
1. Does Word use `w:cnfStyle` at all when printing, or always work it out?
2. Which cells are first and last column in uneven and merged rows?
3. Where do bands start with and without header row, first column, several header rows, hidden or deleted rows?
4. For each text and paragraph setting: which wins between document defaults, Normal, table style, condition, paragraph style and direct, in each mode?
5. What exactly does `overrideTableStyleFontSizeAndJustification` change, for which sizes and alignments?
6. What does `differentiateMultirowTableHeaders` change for 2 and more header rows?
7. Are band sizes of 0 and absent the same, and do they match Microsoft's note?
8. What counts when the style ID is missing, unknown, or of another type?
9. Do borders from a condition (inside lines, outer lines) apply to the region's edge or to each cell?
10. What does `useWord2002TableStyleRules` change: borders, margins, text formatting against Normal, order of conditions?
11. Are bands counted again on a new page or after a repeated header?
12. Do toggles such as bold behave as in Word 2016 or as before in the reference version?
13. Does a directly following table with the same style continue the bands?
14. Style B is based on A and both have the same condition: are they joined setting by setting or does B's replace A's? Does B's own text formatting beat A's condition?
