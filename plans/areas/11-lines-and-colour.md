# 11. Underline, strikethrough, highlight, colour
Lines along text, its colour and its marker. Borders and shading of text are [12](12-text-borders.md), effects [13](13-text-effects.md).

## Settings
- **Underline** `w:u` `w:val`: `single` (455 of 906 documents), `words`, `double` (3), `thick` (4), `dotted`, `dottedHeavy`, `dash`, `dashedHeavy`, `dashLong`, `dashLongHeavy`, `dotDash` (1), `dashDotHeavy`, `dotDotDash` (1), `dashDotDotHeavy`, `wave` (1), `wavyHeavy`, `wavyDouble`, `none`. No `w:val`: what the style says.
- **Its colour** `w:color`, `w:themeColor`, `w:themeTint`, `w:themeShade` on `w:u`. Absent or `auto`: the text's.
- **Strikethrough** `w:strike`, **double** `w:dstrike`, toggles.
- **Highlight** `w:highlight`: `black`, `blue`, `cyan`, `green`, `magenta`, `red`, `yellow`, `white`, `darkBlue`, `darkCyan`, `darkGreen`, `darkMagenta`, `darkRed`, `darkYellow`, `darkGray`, `lightGray`, `none` (6%). Newer modes have other shades of some.
- **Colour** `w:color` (50%): `w:val` RGB or `auto`; `w:themeColor`: `dark1`, `light1`, `dark2`, `light2`, `text1`, `background1`, `text2`, `background2`, `accent1`, `accent2`, `accent3`, `accent4`, `accent5`, `accent6`, `hyperlink`, `followedHyperlink`, `none`; `w:themeTint`, `w:themeShade` 00 to FF; both: tint wins.
- **Theme's names** `w:clrSchemeMapping`: `w:bg1`, `w:t1`, `w:bg2`, `w:t2`, `w:accent1` to `w:accent6`, `w:hyperlink`, `w:followedHyperlink`, each `dark1`, `light1`, `dark2`, `light2`, `accent1` to `accent6`, `hyperlink` or `followedHyperlink`.
- **Spaces at a line's end** `w:ulTrailSpace` (123). **More room below Asian text** `w:spaceForUL` (99). **Tab after a number** `w:underlineTabInNumList` (42). **Colours print black** `w:printColBlack`.

## Not in the file
- Place and thickness: the font's `post` and `OS/2` values, rounding to dots, limits by the descent; one line averaged over runs of mixed fonts and sizes.
- Drawing of dots, dashes and waves: lengths, gaps, phase, joins between runs, ends.
- **Automatic colour:** black or white, by the brightness of shading, highlight, cell, box or page behind it.
- What is covered: spaces at line ends, tabs, symbols, pictures in line, marks without width, numbers of lists, the added hyphen, the paragraph mark.
- Order of drawing: highlight, shading, letters, lines. Colour calculation of tint and shade. Links' colour comes from the `Hyperlink` style.
- Print options: "Print in black and white" of the printer, "Print background colors and images".

## Where it can be set
Direct, character and paragraph style, defaults, table style, numbering level, paragraph mark. `w:highlight` isn't allowed in styles, by Microsoft's notes.

## Works together with
Raised text (8), capitals (9), spacing and width (10), tabs and leaders (19), justified gaps (17), exact line heights (20), mixed sizes, right-to-left (64), vertical text, where the line may change sides (63), tracked changes, which add lines and colours (61), fields.

06 where kerned or spaced text is cut, lines are cut too. 14 which symbols, spaces and marks without width get a line. Also 02, 12, 13, 16, 22, 23, 33, 34, 43, 48, 49, 59, 65, 66, as their entries say.

## Extremes
Underlined spaces only, tabs only, a whole empty line; 1 and 1638 pt; ten fonts in one line; a line broken over pages; white on white; `auto` on a theme fill; RGB in small letters, short or with `#`; a theme colour that disagrees with `w:val`; a missing theme; highlight under raised letters and beside a picture; a style's highlight.

## Questions for step 2
1. Place, thickness, pattern and ends of each of the 18 underlines, by font, size and mode?
2. How does a line run through mixed fonts, sizes, colours, languages, raised letters and small capitals? Which runs share one?
3. What's underlined, struck or highlighted at line ends, tabs, objects, breaks and empty paragraphs?
4. Exactly when does `auto` turn white, for each kind of background, pattern and mode?
5. How are `w:themeTint` and `w:themeShade` worked out, and which value wins when both RGB and theme are given?
6. What do `w:strike` and `w:dstrike` do together, and across style levels?
7. What rectangle does highlight cover for each line spacing, and which wins over shading?
8. What does each of `w:ulTrailSpace`, `w:spaceForUL`, `w:underlineTabInNumList` and `w:printColBlack` change, in each mode? Does the last one also turn underlines, highlight and shading black, and in a PDF too?
9. What do highlights in a style or numbering level do in a file that has them?
10. Which shade does each highlight name have, in each mode?
11. With `words`, which spaces, signs and pictures in the middle of a line interrupt the underline?
12. Does a link ever print in the `FollowedHyperlink` style, because it was visited or through `w:history`?
