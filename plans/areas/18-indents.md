# 18. Indents
Distance of a paragraph from the sides of its column. Tab stops made by indents are [19](19-tabs.md); list levels' indents come through [27](27-numbering.md); tables' indent is 28.

## Settings
- **On `w:ind`**, twips: `w:left` or `w:start` (52% of documents), `w:right` or `w:end` (26%), both −31680 to 31680, negative in 17%; `w:firstLine` (33%), `w:hanging` (23%; wins over `w:firstLine`), both 0 to 31680.
- **In characters** (7%), hundredths: `w:leftChars`, `w:startChars`, `w:rightChars`, `w:endChars`, `w:firstLineChars`, `w:hangingChars`. Microsoft: a value other than zero beats twips, also from a lower level; zero cancels the lower level's characters.
- **Mirrored** `w:mirrorIndents` (0.1%): inside and outside; Microsoft: ignored in tables, and a hanging indent is wrong on odd pages. `w:compatSetting` `doNotFlipMirrorIndents` (497).
- **Right indent fits the character grid** `w:adjustRightInd`; on if absent.
- **Beside objects** `w:doNotSuppressIndentation` (303): count the indent from the object or the margin.
- **Direction** `w:bidi`: left and right change sides.
- **Divisions from web pages:** `w:divId` `w:val` on a paragraph names a `w:div` with `w:id` in the web settings (`w:webSettings`, `w:divs`, `w:divsChild`): `w:marLeft`, `w:marRight`, `w:marTop`, `w:marBottom`, `w:blockQuote`, `w:bodyDiv`. Rare (1 of 613 files); whether print uses them isn't known.

## Not in the file
- Rounding of each part; sums. The width of a "character": default size, paragraph's size, grid pitch.
- Smallest line width; what Word does when left and right indents cross, or leave less than a letter.
- Attributes are inherited one by one: a style's `w:hanging` with a direct `w:left`.

## Where it can be set
Direct, paragraph style, defaults, table style with conditions, numbering level. Notes describe an order between style and level, for each attribute.

## Works together with
Tabs, numbers and bullets, alignment, borders (the box moves with the indents, 22), frames (24), cells and their margins (30), columns (42), objects (50), mirrored margins (39), grid (45), text boxes, line numbers.

Also 07, 15, 25, 34, 37, 38, 48, 63, 64, 66, as their entries say.

## Extremes
−31680 and 31680 and beyond; a negative first line or hanging; past the paper; left and right crossing; hanging more than left; first line longer than the line; both `w:firstLine` and `w:hanging`; `w:left` with `w:start`; characters of 1, 99999 and negative; narrow cells and columns; pages 1 and 2 mirrored, in a right-to-left paragraph.

## Questions for step 2
1. Which attribute wins when several stand for one side, on one level and between levels?
2. Letter size behind "characters", for each of the four, with grid, mixed sizes, tables and styles?
3. What's the smallest line, and how do letters fall when there's no room?
4. What does mirroring do with each attribute, in both values of `doNotFlipMirrorIndents`, in columns, cells, boxes, headers and notes?
5. When does `w:adjustRightInd` move the right edge, in which mode and alignment?
6. How do indents behave beside floating objects, with and without `w:doNotSuppressIndentation`?
7. → [22](22-paragraph-borders.md), question 12.
8. Are half twips and dots rounded the same in every place and direction?
