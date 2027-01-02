# 37. Floating tables
Tables with text around them. Position of pictures and shapes is 49, wrapping around them 50, frames 24.

## Settings
- **Position**, `w:tblpPr` (8%):
  - **Measured from**: `w:horzAnchor`, `w:vertAnchor`: `text`, `margin`, `page`. Absent: text across, margin down (the standard says page).
  - **Distance**: `w:tblpX`, `w:tblpY` in twips. Word stores 1 more than it means, so 1 is read as 0. Negative values occur in files though Microsoft's note lists 0 to 32767.
  - **Alignment instead of distance**: `w:tblpXSpec` `left`, `center`, `right`, `inside`, `outside`; `w:tblpYSpec` `inline`, `top`, `center`, `bottom`, `inside`, `outside`.
  - **Gap to the text**: `w:leftFromText`, `w:rightFromText`, `w:topFromText`, `w:bottomFromText`, twips 0 to 32767; absent: 0.
- **Overlap with other floating tables**, `w:tblOverlap` `w:val`: `never`, `overlap`. Absent: overlap.
- **Old option** `w:doNotBreakConstrainedForcedTable` ([3](03-layout-options.md)): don't break a floating table that is forced to fit.
- Dialog: Table Positioning: across Left, Right, Center, Inside, Outside or a number, from Margin, Page, Column; down Top, Bottom, Center, Inside, Outside or a number, from Margin, Page, Paragraph; distance from text (0.13 in left and right for a new table); with "Move with text" (the vertical anchor `text` or not) and "Allow overlap".
- Word ignores the position if `w:tblpPr` has no attributes; if X and Y are 0 with `text` across and not `text` down; and for tables in a text box, footnote, endnote or comment.

## Not in the file
- The anchor is the next paragraph after the table; which page it picks when the table doesn't fit.
- How lines are shortened beside the table, and how narrow a gap Word leaves empty instead of filling.
- How a floating table breaks over pages, and where the text goes on.
- Horizontal position always counts from the left, also in right-to-left text.
- Moving down or aside when tables, frames or objects would overlap.

## Where it can be set
Direct on the table only; not in styles or row exceptions.

## Works together with
- [28](28-table-widths.md) width and its rounding; alignment and indent are replaced by the position. [35](35-tables-across-pages.md) breaking. [36](36-nested-tables.md) floating inside a cell. [39](39-paper-margins.md) inside and outside with facing pages. [41](41-headers-footers.md) floating tables in headers push or don't push the text. [42](42-columns.md) text means column. [40](40-sections-breaks.md). [47](47-notes.md) notes below it. 15, 17, 18: lines beside it, indents, justification. 22: borders of paragraphs beside it. 24, 49, 50: frames and objects at the same place. 64.
- 3: `doNotBreakWrappedTables`, `allowTextAfterFloatingTableBreak`, `useWord2002TableStyleRules`, `shapeLayoutLikeWW8`.
- 23 keep with next above a floating table. 21 the anchor paragraph's space before, and gaps next to spacing. 27 numbers inside and beside a floating table. Also 32, 46, 70, as their entries say.

## Extremes
- Off the page on each side; over the margins; taller and wider than the page; gap beside it of 0, 0.9, 1 and 1.1 in; two tables wanting one place; several anchored to one paragraph; anchor paragraph at the page end; table as last thing in a section, a cell, a document.
- `inline` with a distance; both alignment and distance; text anchored with negative Y; 1 twip.
- Header, footer, cell, columns, facing pages, turned page text. Modes 15 to 11.

## Questions for step 2
1. What exactly is the vertical `text` origin: top of the anchor paragraph with or without its space before, or the line?
2. For every anchor and alignment: the table's edge, its border or its first text at the named place, per mode?
3. What happens when the table doesn't fit below its anchor: moves, splits, runs off?
4. How does the text beside and after a broken floating table go on, on the first and the later pages, with each value of `allowTextAfterFloatingTableBreak` and `doNotBreakWrappedTables`?
5. How narrow may a strip of text beside the table be before Word leaves it empty? On both sides at once?
6. What is the exact rule for ignoring `w:tblpPr`, and is a table in a text box laid out inline then?
7. How do `never` and `overlap` move tables, frames and objects, and which one yields?
8. What do the four gaps mean at page edges, above headings, next to paragraph borders and spacing?
9. How are centred and right-aligned positions rounded (a dot is open in our notes)?
10. Does a floating table in a header push the body text?
11. What are `inline`, `inside` and `outside` downwards?
12. Do repeated headers and can't-split rows work in floating tables?
13. A floating table inside a cell or inside another floating table: what are `page`, `margin` and `text` there, which paragraphs make room, also earlier ones, and how does it split over pages?
14. Where do footnotes of a floating table stand, also when it splits?
