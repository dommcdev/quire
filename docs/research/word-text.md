# How Word positions plain text

Where Word puts each glyph and baseline in its PDF, measured in December 2026. [`tools/word_text.py`](../../tools/word_text.py) implements it. The generators, Word's PDFs and all checks are in `quire-corpus/sweep/phase2-text/`.

**Reference:** Word 16.0.20729 (en-US), Windows 26300, PDFs exported by Word itself (`ExportAsFixedFormat`) with Microsoft Print to PDF as the printer, 600 dpi, Windows' own font files. Fonts: Arial, Times New Roman, Calibri and Aptos in all four styles; Verdana, Cambria, Tahoma and Courier New regular. ASCII text, 8–36 pt. Other printers, screens and scripts weren't measured, nor were page breaks.

## Match on unseen text

Predictions were saved before Word printed the documents: random text, fonts, styles, half-point sizes, margins, indents, alignment, spacing, kerning, ligatures and compatibility modes, on Letter and A4 pages.

| Blind run | Line breaks | Baselines | Glyph positions | Lines with every number equal |
| --- | --- | --- | --- | --- |
| Seed 7001, 100 documents | 1,605 of 1,605 | 1,601 of 1,605 (99.8%) | 74,938 of 75,175 (99.7%) | 1,470 of 1,605 (91.6%) |
| Seed 7002, 180 documents, after two fixes | 2,822 of 2,822 | 2,817 of 2,822 (99.8%) | 130,816 of 130,912 (99.93%) | 2,781 of 2,822 (98.5%) |

A glyph counts only if the number in the PDF is identical. In seed 7002, 37 of the 41 inexact lines are justified, and all 5 wrong baselines are off by one dot in documents with mixed spacing. A third blind run by the coordinator (seed 9417, 60 documents) matched 968 of 968 line breaks, 966 of 968 baselines and 46,415 of 46,491 glyphs. The fixes between the first two runs were how margins on half dots round, and where indented centred and right-aligned lines end.

## Units

| Unit | Used for |
| --- | --- |
| 1/2048 em × nominal size, exact | Layout widths and heights |
| 1/1024 twip | Line fitting, line heights |
| 1/786432 inch (1/8192 of a 96 dpi pixel) | Positions, just before they become dots |
| Dot: 1/600 inch = 2.4 twips = 0.12 pt | Everything printed: font size, advances, line positions |
| 1/3000 inch = 0.024 pt | Numbers in the PDF |

`round` is half up. `dots(v)` rounds to 1/786432 inch, then to a dot. This is why exact half dots go down for some twips (18 and 54 of every 60) and up for others (6, 30, 42).

**Two layers.** Line breaks and line heights use exact widths at the nominal size. Glyph positions are then rebuilt in whole dots at the rounded font size and pulled back towards the exact ones. Printed widths never change line breaks.

## Horizontal

1. **Font size** · *confirmed*. `em = round(size / 0.12)` dots, so 11 pt prints as 92 dots, 11.04 pt.
2. **Line fitting** · *confirmed*. Words fit while the exact width without trailing spaces is ≤ the line width + 2/1024 twip. Lines may end after a space or after a hyphen between letters.
3. **Squeezed spaces** · *confirmed*. In justified text of mode 15 one more word stays if the spaces shrink by at most a quarter, and by at most half of what each would stretch without that word. Modes 11, 12 and 14 never squeeze Latin text.
4. **Starting advances** · *confirmed*. Without kerning and ligatures: the advance of DirectWrite's `GetGdiCompatibleGlyphMetrics` with natural widths, at `em` pixels. With either on: `round(shaped advance at em)`, kerning included.
5. **Correction** · *confirmed*. Go through the line in windows. A window takes glyphs while `R(X) ≤ 1023`, where X is the exact width from the window's start and `R(X) = round(X × (1 + 1/12800))`. At each glyph, if the printed width differs from `R(X)` by 2 dots or more, change the glyph before it by one dot. The window's last glyph takes what's left, so every window ends on `R(X)`. Runs, fonts and sizes don't interrupt windows.
6. **Line start** · *confirmed*. `dots(margin) + dots(indent)`, rounded separately. The line's printed end is `dots(text width) − dots(indent)`. Right-aligned lines start at that end minus the printed width without trailing spaces; centred ones at half of it, rounded down.
7. **Justification** · *likely*. Free width is shared equally among the spaces. In mode 15, spaces that kerning made unequal first grow in proportion to their widths, up to half. Each share is added to the space's exact width, and `round(share × (1 + 1/12800))` to its starting advance. The last visible glyph ends exactly on the margin.
8. **Kerning** · *confirmed for OpenType `kern`*. All eight fonts match HarfBuzz's `kern`, `liga`, `clig` and `calt`. With ligatures on, a font that has only an old `kern` table (Tahoma) isn't kerned. With ligatures off it is, the whole amount on the first letter.

## Vertical

9. **Font metrics** · *confirmed*. With `USE_TYPO_METRICS` (Aptos): the typographic ascender, descender and gap. Otherwise `usWinAscent`, `usWinDescent`, and a gap of `max(0, hhea.lineGap − (win height − hhea height))`.
10. **Mixed lines** · *confirmed*. The largest `ascent + gap` plus the largest `descent`.
11. **Line spacing** · *confirmed*, except some exact heights (see Unexplained). Heights stay exact and add up unrounded down the page.

    | Setting | Ascent (with gap) and descent |
    | --- | --- |
    | Single | As they are |
    | Multiple above 1 | As they are; the extra goes below |
    | Multiple below 1 | Both multiplied |
    | At least | The extra goes above |
    | Exact | 80% of the height above the baseline, 20% below |

12. **Between paragraphs** · *confirmed*. The larger of space after and the next paragraph's space before. Space before belongs to the first line, space after to the last.
13. **Baseline** · *confirmed*. With `t = dots(top)`, `a = dots(before) + dots(ascent + gap)`, `d = dots(descent)`, `H` the exact height and `below` the extra plus space after:
    - Something below: `t + max(a, dots(H + below) − d − dots(below))`, where `H` leaves out the extra.
    - Nothing below: `min(t + dots(H), dots(top + H)) − d`. If `a + d > dots(H)` and the descent has the smaller fraction, `d` is one less.

## PDF numbers

- **Page coordinates** · *likely*. `u = round(round16(dot × S))` in 1/3000 inch, where `round16` rounds to 1/16, then `u × 0.024` in five significant digits. `S = 5 × h/(h − 4)`, with `h` the page size in 0.01 mm. Letter's height needs `h = 27900` instead of 27940. The numbers differ from exact dots by up to about 5 units over a page.
- **`TJ`** · *confirmed*. In single precision, sum the font's `/Widths` / 1000 and the printed advances / font size separately. When they differ by 0.003 or more, write `trunc(difference × 1000 + 0.5)` and reset both sums. Rounded `/Widths` explain most numbers; they aren't spacing.
- **`Tc`** · *likely*. If the first seven advances all differ from `/Widths` by the same amount within 0.01 pt, that amount is written as `Tc` and the rest as `TJ`.
- **Operations** · *likely*. A new one starts at each run, before and after a hyphen inside a word, and in long lines after 125, 250 and 256 glyphs, repeating every 256. Some lines split elsewhere for no known reason. Splits don't move glyphs, so the checks take them from Word's PDF.

## Compatibility modes

One set of rules covers modes 11, 12, 14 and 15. Only rules 3 and 7 depend on the mode.

## Unexplained

- **End of justified lines.** In about 7% of them the last two letters share a dot differently than predicted. The line's end is right. A few left-aligned lines (2 of about 2,250) show the same before their trailing space.
- **Multiple and mixed spacing.** 5 of about 2,270 lines of multiple spacing sit one dot lower than predicted, all with a top within 0.01 dot of a half. The 5 baselines of seed 7002 weren't traced.
- **Exact heights on half dots.** All 91 lines at 12.3 and 16.5 pt are off by one dot, while all 99 at 9.9 and 18.9 pt are right. Only heights 6 twips past a multiple of 12 are affected.
- **Hinted advances.** `floor(advance at em + 0.54)` equals DirectWrite's in 99.5% of glyphs, and 96% of lines then come out the same. The rest is hinting in Arial and Times New Roman; their font programs decide it. FreeType doesn't reproduce it as tried.
- **Tahoma's old `kern` table** in justified lines, and a hyphen before a kerned letter: a dot or two off.
- **Page scale** for paper other than Letter, Legal and A4.
- **Squeezing at the limit.** One line was squeezed at 50.02% of the stretch.

## What a layout engine needs

- **Two results per line.** Exact widths decide breaks, heights and alignment space. Device positions come from a separate step that knows the resolution. Don't feed printed widths back into layout.
- **Units.** Exact font units × size in 64-bit floats, or integers of at least 1/1024 twip. A 32-bit float in points is too coarse for the ties above. Line tops must add up unrounded over the whole page.
- **Per glyph:** ID, character cluster, exact shaped advance, whole-dot advance.
- **Per line:** exact top, space before, ascent with gap, descent, extra and space after, kept apart; the exact width; printed start and baseline in dots; and whether it was squeezed or justified.
- **Per run:** nominal size, and em in dots for the device.
- **The correction runs over a line**, across runs and fonts, after alignment is known. It can't be done per run or cached per word.
- **How much it matters:** a printed glyph starts at most 2.9 dots (0.35 pt) from its exact position, 0.5 dots in the median. Drawing exact advances therefore misses most glyphs by more than 0.02 pt.
- **Hinted advances need a decision:** ship a table measured on Windows, reproduce the hinting, or accept linear widths for the 0.5%.
