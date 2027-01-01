# 07. Sizes, bold, italic
Size of letters and their bold or slanted form. Smaller letters for superscript are [08](08-superscript-and-raised.md), for small capitals [09](09-capitals.md); the toggle rule is in [25](25-styles-and-themes.md).

## Settings
- **Size** `w:sz`, in half points: 2 to 3277 in Microsoft's notes, 1 to 1638 pt in the dialog. Absent everywhere: 10 pt when defaults exist, otherwise Word's own. In documents: 12 (597), 11 (462), 10 (370), 14 (365), 9 (210), 16 (208), 8 (133), 18 (120), 13 (75), 20 (74), 10.5 (65), and 5 to 72 in all. 12% use half sizes.
- **Size for complex scripts** `w:szCs`: used instead when the run has `w:rtl` or `w:cs`.
- **Bold** `w:b` (90%), **italic** `w:i` (42%), and `w:bCs`, `w:iCs` for complex scripts. `w:val` on or off.
- **Cut heights** `w:truncateFontHeightsLikeWP6`: points become whole pixels by cutting.

## Not in the file
- The printed size is a whole number of printer dots.
- Which file is bold: family of four, families with more weights (`Aptos SemiBold`, `Arial Black`), fonts that are bold already, variable fonts.
- **Simulated** bold (outline made thicker, each letter wider) and italic (slant), alone and together, in each kind of font, also for a letter from a fallback font.
- Grow and Shrink, and the sizes named in Chinese (小四), only choose a number.

## Where it can be set
Direct, character and paragraph style, table style with its conditions, numbering level, defaults, paragraph mark. Bold and italic are toggles: two style levels can cancel each other. Rules for size in tables: 34.

## Works together with
Line height (4, 20), kerning limit (6), symbols, bullets (bold and italic aren't inherited by them), raised text, character grid (45), leaders, indents in characters (18), drop caps (24), pictures in line.

Also 05, 09, 11, 13, 34, 64, 65, as their entries say.

## Extremes
1, 1.5 and 1638 pt; 0, 1, 3276, 3277, 3278, 4000, empty; odd numbers with decimals or a unit; letters taller than the page or the cell; bold in a font with only a bold face; bold italic with one of the two missing; mixed sizes within a word.

## Questions for step 2
1. What does a size outside 2 to 3277 do? And a strict file's `11.3pt`?
2. What does `w:szCs` change besides letters: spaces, digits, line height, the paragraph mark?
3. Which digits, spaces and punctuation in a complex run take `w:bCs`, `w:iCs` and `w:szCs`?
4. By how much do simulated bold and italic change outline, width, height and hinted widths, by size and font?
5. Which face does `w:b` choose in families with many weights, and for a face named in `w:rFonts`?
6. Does a larger or bolder paragraph mark or space change the line's height: in an empty paragraph, a line of spaces, in the middle and at the end of a line? Does it change the list number?
7. Does `w:truncateFontHeightsLikeWP6` still work?
