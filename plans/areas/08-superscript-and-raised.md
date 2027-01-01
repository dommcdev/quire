# 08. Superscript, subscript, raised and lowered text
Text off the baseline. Numbers of notes use the same but are styled in 47; equations are 66; `w:textAlignment`, which moves all letters of a line, is [20](20-line-spacing.md).

## Settings
- **Superscript, subscript** `w:vertAlign` `w:val` (15% and 2% of documents): `baseline`, `superscript`, `subscript`.
- **Raised, lowered** `w:position` (2%): half points, negative is down; the dialog allows 0 to 1584 pt. Size unchanged.
- **Don't make lines taller** `w:noSpaceRaiseLower`: letters may be cut off.

## Not in the file
- Size and height of superscript: a fixed share, or `OS/2` `ySuperscriptYSize`, `ySuperscriptYOffset` and their subscript pair; rounding to dots. Notes: under superscript an underline stays where it was, under subscript it moves and gets thinner.
- Letters that are superscripts by themselves (², ₂, ª, ᵗ), and automatic "1st" while typing.
- Nested use: a raised run with superscript; the real superscripts of a font (`sups`, `subs`), which Word isn't known to use.

## Where it can be set
Direct, character and paragraph style, defaults, table style, numbering level, paragraph mark.

## Works together with
Line height in every rule of spacing, and exact heights that cut letters (20). Underline, strikethrough, highlight, borders and shading (11, 12). Kerning (6), small capitals (9), letter spacing (10), Asian text and the grid (45, 63), pictures in line with `w:position` (48), fields, equations.

Also 04, 07, 14, 47, 69, as their entries say.

## Extremes
1 pt and 1638 pt; −3168, −1, 1 and 3168 half points and beyond; the only run of a line; first line of a page and of a cell, where raised letters leave the text area; lines of exact height; both kinds in one line; superscript in a bullet or number; on an empty paragraph's mark, tab or space.

## Questions for step 2
1. Size and offset of superscript and subscript for each font and size, and how they're rounded?
2. Are the letters of a superscript run hinted, kerned and placed at the smaller size?
3. How much taller does the line get, above and below, for each line-spacing rule and mode?
4. What do `w:position` and `w:vertAlign` give together?
5. Where are underline, strikethrough, highlight, border and shading on such text and its neighbours?
6. Does a raised space, tab or paragraph mark change the line's height or baseline?
7. What's cut off with exact heights and `w:noSpaceRaiseLower`, in print?
8. Is `w:position` limited, and what happens past the limit?
