# 19. Tabs and leaders
Jumps to a position in the line, and dots in between. The tab after a number belongs to [27](27-numbering.md), but follows these stops.

## Settings
Shared type: `w:CT_NonNegativeShort/`.
- **Stops** `w:tabs`, `w:tab` with `w:pos` −31680 to 31680 twips, and `w:val`: `left` or `start` (20% of documents), `center` (10%), `right` or `end` (12%), `decimal` (0.1%), `bar` (a line, not a stop), `clear` (removes an inherited stop), `num` (old lists). At most 64 stops, as far as is known.
- **Leader** `w:leader` (3%): `none`, `dot`, `hyphen`, `underscore`, `heavy`, `middleDot`.
- **Default stops** `w:defaultTabStop`: twips, 0 to 32767, 720 if absent.
- **The tab itself** `w:tab` in a run, or U+0009 in `w:t`.
- **Absolute tab** `w:ptab` (2%): `w:alignment` `left`, `center`, `right`; `w:relativeTo` `margin`, `indent`; `w:leader` `none`, `dot`, `hyphen`, `underscore`, `middleDot`.
- **Old options:** `w:noTabHangInd`, `w:doNotUseIndentAsNumberingTabStop`, `w:forgetLastTabAlignment`.

## Not in the file
- Order of search: own stops, hanging indent, default stops; stops closer than 25 twips; stops left of the start, beyond the right indent and beyond the margin.
- A text too wide for its right or centred stop; a tab at a line's end; what moves to the next line.
- **Decimal stop:** which character counts (Windows' setting; Microsoft says Word ignores `w:decimalSymbol`; or both `.` and `,`), numbers with groups, signs, brackets, text without a number; a cell with one decimal stop aligns without any tab.
- **Leaders:** grid from the page's edge, pitch, font, size, colour and bold of the tab's run; letter spacing and width; `heavy`.
- Bar: thickness, height between lines and paragraphs.
- Ctrl+Tab in cells is an ordinary tab.

## Where it can be set
Stops: direct, paragraph style, defaults, table style, numbering level. They add up over levels, and `clear` takes away.

## Works together with
Indents (18), alignment (17), line breaks (15), numbers, contents lists (59), right-to-left: everything mirrored (64), cells' margins, columns, text beside objects (50), underlined and struck tabs (11), letter spacing (10), frames, headers with `w:ptab` (41), mode: what lies past the margin differs.

58 page numbers at right-aligned stops. Also 02, 06, 07, 12, 22, 26, 28, 38, 48, 55, 63, 66, as their entries say.

## Extremes
Default of 0, 1, 32767; stops at 0, negative, at the margin, one twip past it, past the paper; 64 and 65 stops; two stops at one place with other kinds; clearing with a slightly other position; 30 tabs in a row; a tab alone in a paragraph; leaders in 1 and 72 pt; a decimal in a narrow cell.

## Questions for step 2
1. In which order are stops searched and merged, and by what tolerance is one cleared or dropped?
2. What does a tab do when no stop is left before the right indent, the margin, the cell's or column's edge, in each mode?
3. How are centred, right and decimal pieces placed when they don't fit?
4. Which character does a decimal stop take, in which Windows language, and when does a cell align without a tab?
5. Where do leader signs stand, how many, in which font and style, and how does `heavy` look?
6. What does `bar` draw, in which colour, for which lines, and through spacing and borders? Do the default stops before it stay, unlike before other stops?
7. Where do the six kinds of `w:ptab` go, in indents, columns, cells, boxes and right-to-left text? What if there are two in a line, own stops too, or the text is already past the place?
8. In centred, right-aligned and justified paragraphs with tabs: where does the piece before and after each kind of stop stand?
9. Where are default stops counted from: margin, indent, cell, column, box? Negative side too?
10. Do stops add up between table style, defaults, style, level and paragraph?
11. Which spaces before the next tab count when a piece is set at a right, centred or decimal stop: plain, em, no-break, hidden?
12. What do `num` stops, default stops of 0 and 32767 and more than 64 stops do? Can `clear` take away a default stop?
