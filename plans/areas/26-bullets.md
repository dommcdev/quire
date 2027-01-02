# 26. Bullets
Signs and small pictures before a paragraph. Everything lists have in common (levels, inheritance, indents, the tab) is in [27](27-numbering.md).

## Settings
- **Level** `w:lvl` with `w:numFmt` `bullet` (32% of documents), `w:ilvl`, reached through `w:numPr`.
- **Sign** `w:lvlText` `w:val`: any text up to 31 characters, `%1` stays as it is; usually U+F0B7 in Symbol, `o` in Courier New, U+F0A7 in Wingdings; `w:null`.
- **Its look** `w:rPr` of the level: font, size, colour, position, spacing, width, hidden.
- **Place** `w:lvlJc`: `left`, `center`, `right`. **Then** `w:suff`: `tab`, `space`, `nothing`.
- **Picture bullet** `w:numPicBullet` with `w:numPicBulletId` and a `w:pict` or drawing, used by `w:lvlPicBulletId` (0.2%).

## Not in the file
- Fonts: what a symbol code becomes in Symbol, Wingdings, Webdings, in an ordinary font, in a missing font, by its character set and family.
- What the sign takes from the paragraph mark (size, colour), and that bold and italic aren't taken.
- Picture: shown at the height of the letters? Which size, which resolution, which baseline.
- A bullet with only spaces, or no text, still has its tab.

## Where it can be set
Numbering level, `w:lvlOverride`, numbering style, paragraph style through `w:numPr`, paragraph mark's formatting. `w:rStyle` and `w:highlight` in a level don't count, by Microsoft's notes.

## Works together with
Fonts (5), symbols (14), line height: a tall bullet makes its line taller (20), indents and tabs (18, 19), alignment (17), right-to-left (64), Asian fonts and the grid, hidden and deleted paragraphs, tracked changes, contents lists, borders around the item (22).

27 one list with both kinds of level. Also 07, 09, 21, 28, 52, 55, 70, 72, as their entries say.

## Extremes
31 and 32 characters; a word, emoji, letter in another script, a mark without a base; 1 and 1638 pt; a picture 1 and 5,000 pixels wide, damaged, missing, EMF, animated; id of a picture that isn't there; `%1` in the text; an empty item; bullet wider than its indent; level 9.

## Questions for step 2
1. Font, size, colour and style of a bullet from level, paragraph mark, styles and defaults?
2. What appears for codes F020 to F0FF and 20 to FF, by font, character set and hint, when the font is there and when it isn't?
3. Size, place, baseline and resolution of picture bullets? Do size and colour of the text change them?
4. How much taller does a large sign or picture make the line, above and below?
5. What does a level with both text and picture, or with neither, show?
6. What happens to the 32nd character, and to several signs with different directions?
7. Does a bullet take raised position, letter spacing, width, capitals, underline, effects, borders and shading?
