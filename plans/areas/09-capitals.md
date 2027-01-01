# 09. All caps and small caps
Letters shown as capitals without changing the text.

## Settings
- **All caps** `w:caps` (6%), **small caps** `w:smallCaps` (3%): `w:val` on or off. Both on: the standard allows one only.
- **Old size rule** `w:mwSmallCaps`: steps 7, 9, 10, 12, 14, 18, 24, 36, 48, 60, 72, 80, 90 …

## Not in the file
- Size of small capitals: the standard says 2 pt less, Microsoft says "slightly smaller, but not exactly".
- How letters become capitals: ß, ŉ, ǆ, ﬁ, final sigma, Greek accents (άέή), Turkish and Azeri i and ı by language, Dutch ij, Lithuanian dots, Georgian, Cherokee, Cyrillic, letters that grow into two or three. Digits, punctuation and marks: small or full size?
- Font features `smcp`, `c2sc` aren't known to be used.

## Where it can be set
Direct, character and paragraph style, defaults, table style, numbering level, paragraph mark. Both are toggles ([25](25-styles-and-themes.md)).

## Works together with
Language (62), kerning at the join of large and small (6), underline thickness (11), line height (20), width fitting (15), hyphenating capitals (16), superscript (8), letter spacing (10), links and fields (`\* Caps`, `\* Upper`), contents lists that copy text (59), bullets.

07 full size the small one is taken from. Also 14, 64, as their entries say.

## Extremes
1, 2 and 1638 pt; a run of spaces and digits only; the small letter as first or last of a line; mixed sizes; a run that starts in the middle of a word; letters whose capital the font lacks.

## Questions for step 2
1. Exact size of small capitals for every half point, its rounding and its mode? In `w:mwSmallCaps`?
2. Which characters get the small size: digits, signs, spaces, capitals, accents, other scripts?
3. What becomes of each special letter above, by `w:lang`, in both settings?
4. Is the line as tall as full or as small letters, if there are only small ones?
5. Where is text cut in the PDF, and are large and small kerned with each other?
6. What's underlined or struck out how, across both sizes?
7. What happens with both settings on, and with `w:vertAlign`?
