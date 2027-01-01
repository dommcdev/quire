# How Word positions plain text

Where Word puts each glyph and baseline in its PDF, measured in December 2026. [`crates/quire-place`](../../crates/quire-place/src/lib.rs) implements it, and [`tools/word_text.py`](../../tools/word_text.py) is the same model in Python. The generators, Word's PDFs and all checks are in `quire-corpus/sweep/phase2-text/` (first study) and `phase2-place/` (corrections and the Rust comparison).

**Reference:** Word 16.0.20729 (en-US), Windows 26300, PDFs exported by Word itself (`ExportAsFixedFormat`) with Microsoft Print to PDF as the printer, 600 dpi, Windows' own font files. Fonts: Arial, Times New Roman, Calibri and Aptos in all four styles; Verdana, Cambria, Tahoma and Courier New regular. ASCII text, 8–36 pt. Other printers, screens and scripts weren't measured.

## Match on unseen text

Predictions were saved before Word printed the documents: random text, fonts, styles, half-point sizes, margins, indents, alignment, spacing, kerning, ligatures and compatibility modes, on Letter and A4 pages.

| Blind run | Line breaks | Baselines | Glyph positions | Lines with every number equal |
| --- | --- | --- | --- | --- |
| Seed 7001, 100 documents | 1,605 of 1,605 | 1,601 of 1,605 (99.8%) | 74,938 of 75,175 (99.7%) | 1,470 of 1,605 (91.6%) |
| Seed 7002, 180 documents, after two fixes | 2,822 of 2,822 | 2,817 of 2,822 (99.8%) | 130,816 of 130,912 (99.93%) | 2,781 of 2,822 (98.5%) |
| Seed 8001, 240 documents, after the line-end and spacing fixes | 3,754 of 3,754 | 3,735 of 3,754 (99.5%) | 179,427 of 179,601 (99.90%) | 3,720 of 3,754 (99.1%) |
| Seed 8102, 150 documents, after the Tahoma fix | 2,301 of 2,301 | 2,283 of 2,301 (99.2%) | 118,882 of 119,185 (99.7%) | 2,264 of 2,301 (98.4%) |

A glyph counts only if the number in the PDF is identical, and an exact line has every horizontal number right. The later seeds are harder on purpose: half their lines are justified, exact heights are any number of twips, and in seed 8102 every paragraph is kerned and 42% are Tahoma. In seed 8001, 1,358 of 1,390 lines from justified documents are exact (97.7%, from about 93%). In seed 8102 all 280 Tahoma lines that aren't justified are exact, and 665 of 684 that are. A blind run by the coordinator with the first model (seed 9417, 60 documents) matched 968 of 968 line breaks, 966 of 968 baselines and 46,415 of 46,491 glyphs.

**Rust against the model:** equal in every number for all 14,186 lines (689,679 glyphs) of the blind runs, 13,935 of which equal Word's in every number, and for 28,491 recorded calls from the other checks. Its 5,615 tabbed pieces equal Word's. `crates/quire-place/tests/data/` has 55 of the lines with Word's numbers. For the full check, set `QUIRE_PLACE_DATA` to the lab's `out/` folder.

**Page breaks** (`pblind.py`): random documents of one to seven-line paragraphs with random spacing, widow control, keep lines, keep with next and page breaks before, in modes 11, 12, 14 and 15.

| Blind run | Page breaks | Documents with every line on the right page | Baselines |
| --- | --- | --- | --- |
| Seed 1, 150 documents, first model | 547 of 562 | 141 | 8,235 of 8,237 |
| Seed 2, 250 documents, after the keep with next fix for old modes | 965 of 967 | 248 | 13,576 of 13,587 |
| Seed 3, 350 documents, after adding the empty paragraph below | 1,338 of 1,339 | 349 | 19,488 of 19,496 |
| Seed 4, 300 documents, after the two-line fix | 1,162 of 1,162 | 300 | 16,534 of 16,542 |
| Seed 5, 300 documents, final model | 1,153 of 1,153 | 300 | 16,447 of 16,448 |

Every document ends with an empty paragraph, which the first two predictions left out; both misses in seed 2 come from that. The final model has every page break of all five seeds and 74,520 of their 74,521 baselines (seed 4's eight misses went with rule 11's correction). It also has all 14,186 baselines of the older blind runs, which had 37 misses, and all 2,792 with exact heights, which had 330. The remaining line is one dot off, with two parts within 0.0004 dot of a half.

## Units

| Unit | Used for |
| --- | --- |
| 1/2048 em × nominal size, exact | Layout widths and heights |
| 1/1024 twip | Line fitting |
| 1/4096 pt | Line heights, paragraph spacing, page heights and vertical positions; every position, just before it becomes dots |
| Dot: 1/600 inch = 2.4 twips = 0.12 pt | Everything printed: font size, advances, line positions |
| 1/3000 inch = 0.024 pt | Numbers in the PDF |

`round` is half up. `snap(v)` rounds to 1/4096 pt, and `dots(v)` rounds that to a dot. This is why exact half dots go down for some twips (18 and 54 of every 60) and up for others (6, 30, 42).

**Two layers.** Line breaks and line heights use exact widths at the nominal size. Glyph positions are then rebuilt in whole dots at the rounded font size and pulled back towards the exact ones. Printed widths never change line breaks.

## Horizontal

1. **Font size** · *confirmed*. `em = round(size / 0.12)` dots, so 11 pt prints as 92 dots, usually 11.04 pt.
2. **Line fitting** · *confirmed*. Words fit while the exact width without trailing spaces is ≤ the line width + 2/1024 twip. Lines may end after a space or after a hyphen or dash whatever follows it — a letter, digit, quote, bracket (opening or closing), slash, percent, colon, comma, underscore, caret, guillemet, another hyphen, or a no-break space — and whatever stands before it, including a space or an opening bracket. Measured in Word prints sweeping the line width in 1–3 pt steps (mode 15; en and em dashes included); a second set of ten cases (closing bracket, slash, percent, colon, underscore, comma, hyphen+no-break-space+quote, en-dash+quote, em-dash+digit, hyphen at a word's start) was predicted from the rule before printing and all ten broke as predicted. A plain space after a hyphen breaks after the space. A no-break space beside a normal space, in either order or repeated, does not let a line end in or after the run in these prints (left-aligned and justified, modes 11, 14 and 15): the words either side stay together.
3. **Squeezed spaces** · *confirmed*. In justified text of mode 15 one more word stays if the spaces shrink by at most a quarter, and by at most half of what each would stretch without that word. This holds for the paragraph's last line too, which is otherwise not justified. Modes 11, 12 and 14 never squeeze Latin text. Each part of a line beside an object squeezes by itself, not only the last part (1 January 2027, random justified text beside one and two frames in mode 15: allowing it in every part took the lines right from 6,822 to 6,914 of 7,100, with three more documents exact; a hyphen point in an earlier part wasn't checked).
4. **Starting advances** · *confirmed*. Without kerning and ligatures: the advance of DirectWrite's `GetGdiCompatibleGlyphMetrics` with natural widths, at `em` pixels (see [Hinted widths](#hinted-widths)). With either on: `round(shaped advance at em)`, kerning included.
5. **Correction** · *confirmed*. Go through the line in windows. A window takes glyphs while `R(X) ≤ 1023`, where X is the exact width from the window's start and `R(X) = round(X × (1 + 1/12800))`. At each glyph, if the printed width differs from `R(X)` by 2 dots or more, change the glyph before it by one dot. The window's last glyph takes what's left, so every window ends on `R(X)`. Runs, fonts and sizes don't interrupt windows.
6. **Line start** · *confirmed*. `dots(margin) + dots(indent)`, rounded separately. The line's printed end is `dots(text width) − dots(indent)`. Right-aligned lines start at that end minus the printed width without trailing spaces; centred ones at half of it, rounded down. If the printed line passes that end, its last visible glyphs take the difference as in rule 7. With tabs at its start or between its letters it is aligned by its printed width the same way, the gaps counted in whole dots; with a tab at its end the exact place is rounded (159 of 162 such lines printed in modes 12, 14 and 15; the other three are a dot off).
7. **Justification** · *confirmed*. The free width is shared among the spaces in whole 1/4096 pt. Before mode 15 all get the same, and the first spaces one unit more each until nothing is left. In mode 15 spaces that kerning made unequal first grow in proportion to their widths, up to half, and then equally; what the spaces up to each one have got together is cut towards zero to whole units. Each share is added to the space's exact width, and `round(share × (1 + 1/12800))` to its starting advance. The correction runs over the whole line, trailing spaces included. Then the last visible glyph is moved to end exactly on the margin: if it's off by 2 or 3 dots, each of the last 2 or 3 glyphs takes one.

   The units decide totals within 0.005 dots of a tie. Of 3,491 justified lines in four blind sets 3,122 are right, 3,058 before; of the 1,200 lines with a total that close, 5 still differ (the lab's `just5.py` to `just9.py`). All nine lines 3 dots off share them like this; lines further off weren't seen.
8. **Kerning** · *confirmed for OpenType `kern`*. All eight fonts match HarfBuzz's `kern`, `liga`, `clig` and `calt`. With ligatures on, a font that has only an old `kern` table (Tahoma) isn't kerned. With ligatures off it is (the same in Garamond, Century, Arial Narrow and Microsoft YaHei), the whole amount on the first letter: its starting advance is the unkerned one of rule 4 plus `round(kern at the nominal size)`.

   **OpenType features off** · *confirmed*. `enableOpenTypeFeatures=0` uses the TrueType `kern` table even in faces that have GPOS. Without the setting, Word uses this path before mode 15, including when compatibility mode or the settings part is absent. It still obeys `w:kern`: add each pair's adjustment to the exact width of its first letter, and round the adjustment at the nominal size before adding it to the hinted starting advance (rule 4). Aptos 12 `Hello` advances 26 dots at the first `l`, not the GPOS path's 25. Calibri 11 `First line` advances 30 dots at `r`, not 31. The 32 explicit-off documents in `kerning_widths.py` (four fonts, five size/weight combinations, modes 11, 14, 15 and no mode) had 1,956 advance differences before and none after; all 64 OpenType-on controls stayed exact. A second batch (`kerning_switch.py`) checked absent, empty and explicit settings with mixed runs, tabs, line and page breaks and alignment, including Verdana and Tahoma: all 980 legacy advance differences disappeared. Quire has legacy pair data for Aptos, Arial, Calibri, Times New Roman and Verdana, and also uses this path for binary DOC. The remaining line start in each second-batch document predates this rule.

   **Replaced fonts** · *confirmed*. Text in a font Word doesn't have, and sets in another, also takes the legacy path when it's kerned without ligatures, even with the setting on. With `w14:ligatures` on (`contextual` too, which Quire doesn't know) it's shaped like the installed font. `Helvetica` and `Times`, which Windows maps itself, count as installed; `Helvetica Neue`, `Times Roman`, `ArialMT` and `Arial CE` don't. So Liberation Serif 12 `Item` begins with an `I` of 32 dots, Times New Roman and `Times` with 33. All 144 lines of `missing_fonts.py` follow this (nine names, modes 14 and 15), as do all 37 replaced names of `missing_names.py`. In random mixed text (`missing_blind.py`, setting on, no `contextual`) 599 of 628 lines are exact, 373 before.

   **Ligatures** · *confirmed*. A ligature is kerned as its own glyph, on both sides, not as its letters: in Aptos the `ff` before `e` is 26/2048 em wider than `f`'s pair with `e` says, so `ff` in `buffet` at 12 pt takes 60 dots, not 59. The exact widths change with it, so line breaks do too. In `liga_pairs.py` eleven ligatures stand beside every kerned neighbour in eleven faces of the Aptos and Calibri families and Palatino Linotype: all 946 lines are exact, 461 before this and the rule for `/Widths` below.

   **Between runs**, letters are kerned when font, size, bold, italic and spacing are the same. Colour, underline, highlight, strikethrough and raised position don't matter. Text in another language (`w:lang`) isn't kerned with its neighbour; Quire doesn't do this yet.

   **Typed ligature letters** (U+FB00 to U+FB06, such as `ﬀ`) are ordinary letters of the line: in `ec02bf643317` Word places every line containing one on dots, and with them counted as measured letters that document is exact (5,320 glyphs). Other presentation forms weren't checked. Phonetic letters and their marks (to U+02FF) and the narrow no-break space U+202F (in `e6b53978e305`, 98.5% to 99.9% of glyphs exact) are ordinary measured letters too.

   **Automatic hyphens in print.** Mode 15 kerns the last letter with the inserted hyphen, replacing its pair with the next letter of the word. Mode 11 keeps the original pair. Measured in four fonts at 12 and 49 pt; this does not settle the line-fitting threshold or manual soft hyphens.

9. **Tabs** · *confirmed for left-aligned lines that don't wrap*. A tab ends a piece of text, and the correction starts afresh after it. The next piece starts at `dots(margin) + dots(tab stop)`, minus its printed width at a right tab, or half of that rounded down at a centred one. The same holds for default stops. All 2,863 tabbed pieces of the first set start where predicted, and all 2,752 of a second, unseen set (6 fonts, 8–16 pt); every number inside them matches too. Decimal and bar tabs, pieces too wide for their stop and tabs in justified lines weren't measured.

   **Spaces that end the piece** don't count at a centred or right stop, whether a tab, a line break or the end follows, in plain text and in fields. All 648 lines of `tab_spaces.py` match (one or six spaces, or none; four fonts, modes 11 and 15).

   **Field results** are ordinary letters of their line. They share its correction windows, their spaces stretch, squeeze and hang like the others, and they break, align and stand at tabs as the same text would. In Word, the letters of all 384 fields in `field_justify.py` and 528 in `field_words.py` break where the literal text does (four fonts, modes 11, 14 and 15; alone, beside text, bold inside plain text, at tabs, before a page break and beside another field). New operations start at the field's edges, so letters in it can differ from the literal text's by a dot and those after it by two. Quire matches Word in 380 of the 384, and the other four miss in the literal text too; in `field_words.py` it matches all but the 12 lines where Times New Roman kerns `V` with the space before the field: **Word kerns across a field's edge**, which Quire doesn't.

## Vertical

10. **Font metrics** · *confirmed*. With `USE_TYPO_METRICS` (Aptos): the typographic ascender, descender and gap. Otherwise `usWinAscent`, `usWinDescent`, and a gap of `max(0, hhea.lineGap − (win height − hhea height))`.
11. **Mixed lines** · *confirmed*. The largest `ascent + gap` plus the largest `descent`, which may come from different runs. Multiple spacing counts only the tallest single run: with `tallest` the largest sum of the two in one run, it adds `tallest × (multiple − 1)`.
12. **Line spacing** · *confirmed*. Each line's height is `snap(ascent + descent + extra)`, rounded once as a whole. Tops add up in 1/4096 pt down the page: height, `snap(space before)` and `snap(space after)`.

    | Setting | Ascent (with gap) and descent |
    | --- | --- |
    | Single | As they are |
    | Multiple above 1 | As they are; the extra goes below |
    | Multiple below 1 | The descent is multiplied; the ascent is what's left of the height |
    | At least | The extra goes above; it rounds separately from the font's own ascent |
    | Exact | A fifth of the height in 1/4096 pt, rounded down, is below the baseline |

13. **Between paragraphs** · *confirmed*. The larger of space after and the next paragraph's space before. Space before belongs to the first line, space after to the last.

    **HTML automatic spacing** (`w:beforeAutospacing`, `w:afterAutospacing`) · *confirmed, modes 11, 12, 14 and 15* (132 synthetic documents in `sweep/build-pages/auto_in`, `auto2_in`, `auto3_in`):
    - Each flag sets its side to **14 pt (280 twips)**, independent of font and font size, overriding any explicit `w:before`/`w:after` (even larger values) and `w:beforeLines`/`w:afterLines` (even on an active document grid). Setting `w:before` directly on a paragraph does not turn off an inherited `w:beforeAutospacing="1"`; explicit `w:beforeAutospacing="0"` does.
    - **`w:doNotUseHTMLParagraphAutoSpacing`** disables HTML automatic spacing (falling back to explicit `w:before`/`w:after`, or 0 if omitted — not 5 pt), turns off all auto-spacing suppressions below, and makes **all** paragraph spacing cumulative (`prev_after + next_before`) rather than collapsed (`max`).
    - **Boundaries:** `beforeAutospacing` is dropped (0 pt) on the document's first paragraph (even if a list item), the first paragraph of a table cell, header, footer, footnote or text box, and the paragraph immediately following a **floating table** (`w:tblpPr`, while preserving any preceding paragraph's space after; ordinary `w:before` after a floating table and `beforeAutospacing` after an inline table or floating text box are kept). `afterAutospacing` is dropped on the last paragraph of a table cell unless it is a list item; it is **kept** on the last paragraph of a header, footer or footnote (contributing to story height and body push) and before an inline or floating table. Page and section breaks follow rule 16 and `word-pages.md` Part 2.1 (`nextPage` collapses against the outgoing section's space after; `pageBreakBefore` and leading `<w:br w:type="page"/>` keep the collapsed remainder in modes 11–14 and drop in mode 15; automatic breaks and empty page-break paragraphs drop in all modes).
    - **Neighbours, lists and `contextualSpacing`:** Collapses normally (`max`) against ordinary spacing on neighbours. Between consecutive items sharing the same `abstractNumId` (same or different `numId` or `ilvl`), `afterAutospacing` on the first and `beforeAutospacing` on the second both vanish to 0 while ordinary spacing on either neighbour still applies; different `abstractNumId` or list/non-list boundaries keep 14 pt. With `contextualSpacing` on the same style, both sides collapse to 0; one-sided `contextualSpacing` on the first still subtracts its 14 pt `afterAutospacing` from the next paragraph's `before`, except when both belong to the same list definition (where `afterAutospacing` has already vanished).
14. **Baseline** · *confirmed*. With `t = dots(top)`, `d = dots(descent)`, `below = dots(extra + space after)` and `H` the height with space before and after:
    - Something below (`below > 0`): `t + a`, where `a = dots(before + added space) + dots(ascent + gap)`. The whole dots of the parts may miss the height's: with `off = dots(H) − below − d − a`, the line moves down a dot if `off ≥ 1` and up a dot if `off ≤ −2`, never more.
    - Nothing below: `min(t + dots(H), dots(top + H)) − d`. If the parts make more dots than `H`, space before and added space both round to 0, and the descent has the smaller fraction or an equal one, `d` is one less.

    **Vertical text alignment** (`w:textAlignment`: `top`, `center`, `bottom`) · *confirmed, modes 11, 12, 14 and 15* (59 synthetic documents across 9 fonts in `sweep/build-pages/ta_in` and `ta3_in`; blind set of 18 random documents + 3 font sweeps + 6 single-font docs: 268 of 287 spans exact — 93/94 on `center`, 87/94 on `top`, 88/99 on `bottom` — all remaining misses are 1-dot ties, mostly on `line < 1×` mixed-font lines):
    - `auto` and `baseline` align runs on the ordinary baseline.
    - For `top`, `center` and `bottom`, Word places the line's **alignment anchor line** using rule 12 and rule 14 directly, with each run contributing bare ascent `a`, external leading `g` (kept above the aligned ink box) and descent `d`:
      - `top`: above `= g`, below `= a + d`
      - `center`: above `= g + (a + d) / 2`, below `= (a + d) / 2`
      - `bottom`: above `= g + a + d / 2`, below `= d / 2`
      Line height takes `max(above) + max(below)` across the line's runs; multiple spacing above `1×` still scales the tallest single run (`a + g + d`). For `exact` spacing, rule 12's `4/5` baseline becomes the anchor line directly. On an active document grid (`word-pages.md` Part 3), the anchor line centers in the grid slot in the same way.
    - Each run's printed baseline is offset from that whole-dot anchor line `y_anchor` using its GDI vertical metrics `(A, D)` at the printed `em` (`VDMX` `(yMax, −yMin)` skipping charset 0 when `USE_TYPO_METRICS` is off and `em` is listed, else `round(ascent × em / upem)` and `round(descent × em / upem)` using typographic metrics when `USE_TYPO_METRICS` is on and Windows metrics otherwise):
      - `top`: `y_anchor + A − 1`
      - `center`: `y_anchor + ⌊(A − D + 1) / 2⌋`
      - `bottom`: `y_anchor − ⌊D / 2⌋`

## Pages

`quire_place::pages::paginate` does all of this. `quire-layout`'s `flow.rs` has the same rules, and `tests/page_ends.rs` compares the two on random documents.

15. **What fits** · *confirmed, all modes*. A line stays if `top + snap(before) + snap(ascent + descent)` is within the text area's height, with no tolerance: one unit of 1/4096 pt too many moves it. Space that "at least" adds above counts. The extra of multiple spacing and space after don't, so they may hang into the margin.
16. **The first line on a page** · *confirmed*. Its space before is dropped after an automatic break, in every mode. Before "page break before", or a page break that starts the paragraph, mode 15 drops it, while modes 11, 12 and 14 keep it. A page break inside or at the end of the previous paragraph, or in one of its own, counts as automatic. On the document's first page it stays. What is dropped is the space left after rule 13, and it still rounds: the top becomes the text area's minus that space, and rule 14 runs with it.
17. **Where a page may end** · *confirmed*. Take the last line that fits, then go back to the last place that respects all settings:
    - Not after a paragraph with keep with next; not inside one with keep lines.
    - With widow control, at least two of the paragraph's lines on each side. For a paragraph that began on an earlier page, only its lines on this page count.
    - In modes 11, 12 and 14, not inside a paragraph with keep with next either, if all of it fitted. It moves whole.
    - If no place is left, give up keep with next, then keep lines, then widow control.

## Columns

18. **Text edges in columns** · *confirmed, except half dots in mode 15*. A column's left edge is `dots(snap(margin) + Σ snap(width + space))` over the columns before it, and its printed width `dots(width)`. Equal columns are `floor((text width − spaces) / count)` twips wide. Indents and alignment then work as in rule 6, from these two numbers. Blind (`eblind.py`, seed 501, 40 documents with 2 to 4 columns): 1,748 of 1,756 line starts, all 1,240 in modes 11 to 14.

## Underlines, strikethrough and highlights

`quire_place::marks` has these. All positions are whole dots relative to the printed baseline, down is positive, and `scaled(v) = round(v × em / 2048)` for a font value in 1/2048 em. All are *confirmed*.

19. **Underlines.** One run alone: height `h = max(1, scaled(post.underlineThickness))`, top `p = scaled(−post.underlinePosition)`, but not past Windows' descent `D`: `min(p, D − h)`.
    - **`D`** is the descent in the font's `VDMX` table for that em, or `scaled(usWinDescent)` if the table doesn't list it. Table entries for charset 0 are skipped, which matters for Tahoma.
    - **Double:** two bars of `h2 = ⌊(h + 1) / 2⌋`, at `a = ⌊(p + 1) / 2⌋` and `b = max(p + ⌊h / 2⌋, a + h2 + 8)`. If the lower one passes `D`, both move up by the excess. If that puts the upper one above the baseline, it goes to 0, `h2` is at most `⌊(D − 8) / 2⌋`, and the lower one ends on `D`.
    - **Several runs:** neighbouring underlined runs share one line. Its top and height (and a double line's gap) are the runs' own, averaged by printed width and rounded. Here trailing spaces count.
20. **Strikethrough.** Height `h = max(1, scaled(yStrikeoutSize))`, top `−scaled(yStrikeoutPosition)`. Double: two bars of the same height, `h` higher and `h` lower. Each run has its own; neighbours with equal bars are joined.
21. **Highlights** cover the line's text height, the same for every run on the line, without space before, space after, the extra of multiple spacing or the space "at least" adds. With rule 14's `t`, `d`, `H` and `below`, `p = dots(before + added space)`, `a = dots(ascent + gap)`, `e = dots(top + H)` and the baseline `y`:
    - Top: `t` if `p = 0`, otherwise `min(t + p, y − a)`. If nothing is below and `t + dots(H) > e`, `t + p` is one less.
    - Bottom: `e` if nothing is below, otherwise `max(y + d, e − below)`. If the parts make more dots than `H`, `e − below` is one more.
    - Colours: in modes 14 and 15 six of the names have the web's colours: dark blue 00008B, dark cyan 008B8B, dark green 006400, dark red 8B0000, dark grey A9A9A9, light grey D3D3D3; dark magenta and dark yellow keep the old ones. Modes 11 and 12, and DOC files, have the old ones for all. Body, DrawingML and VML boxes are alike (14 colours in 4 modes, 31 December).

**Ends:** where the covered text starts and ends in print. Trailing spaces are never covered, on last lines either.

**In the PDF** each bar is a filled rectangle whose left and bottom edges have the same numbers as text at those dots (all 5,350 checked). Highlights are drawn before the text, the others after it.

**Blind** (`lblind.py`): random runs of mixed fonts, sizes, spacing, alignment and modes. The last two sets include eight faces no rule was found on (Georgia, Segoe UI, Consolas and Trebuchet MS).

| Set | Baselines | Underlines | Double | Strikethrough, single and double | Highlights |
| --- | --- | --- | --- | --- | --- |
| Seed 2, 200 documents | 3,431 of 3,431 | 2,225 of 2,227 | 1,445 of 1,450 | 3,330 of 3,333 | 1,771 of 1,774 |
| Seed 3, 300 documents, final model | 5,228 of 5,228 | 3,395 of 3,398 | 2,092 of 2,092 | 5,014 of 5,017 | 2,824 of 2,826 |

A bar counts only if all four edges are right. Seed 3's eight misses are the ends of bars in four lines where a letter is 1 or 2 dots off. Seed 2's led to the squeezed last lines of rule 3 and the averaged gap of double underlines; the final model has every bar of that set. This run also showed that rule 11 had been wrong for multiple spacing.

## Letter spacing

22. **Letter spacing** (`w:spacing`) · *confirmed*. Every character, spaces and the last one on a line included, gets `snap(spacing)` added to its exact width and the spacing in whole dots, halves away from zero, to its starting advance. So 18 twips add 3686/4096 pt to the one and 8 dots to the other, and −18 twips take 8 dots away. Line breaks, alignment and the correction then work as usual. Spacing turns ligatures off, so such a run follows rules 4 and 8 as if the setting weren't there: hinted widths without kerning, and an old `kern` table counts.

Blind (`sblind.py`, −30 to 120 twips, also in mixed runs):

| Set | Line breaks and baselines | Lines with every number equal | Without justified lines |
| --- | --- | --- | --- |
| Seed 8601, 120 documents, all kerned | 1,940 of 1,940 | 1,876 | |
| Seed 8052, 240 documents, after the half-dot fix | 3,957 of 3,957 | 3,813 | |
| Seed 8053, 240 documents, after the ligature fix; final model | 4,027 of 4,027 | 3,959 (98.3%) | 2,998 of 2,999 |

The final model also has all 1,103 lines of the first trial set. What was left were letters in justified lines, as often as without spacing; rule 7 now explains most of them.

## Hinted widths

Rule 4's widths for unkerned text come from the fonts' hinting programs, but almost all follow one line of arithmetic: `floor((round(64 × advance at em) + 34) / 64)`.

**Measured** on Windows for 60 faces of 18 families, about 550 characters each (Latin, Greek and Cyrillic), at every em from 8 to 1000 dots. At Word's half-point sizes from 6 to 72 pt the rule, with the switch for large sizes below, is right for 4,392,109 of 4,397,379 widths (99.88%).

- **Faces that differ:** all four styles of Arial and Times New Roman, Verdana regular, Georgia italic and bold italic, Comic Sans, Palatino Linotype's styles and Franklin Gothic: 0.1–2% of their widths, nearly always by one dot. In Aptos one letter (ŀ) differs.
- **No difference** at these sizes in Calibri, Cambria, Courier New, Tahoma, Trebuchet, Segoe UI, Consolas, Candara, Constantia or Corbel, apart from 6 widths of rare characters.
- **Large sizes:** some fonts stop hinting: from em 401 (48 pt) in Franklin Gothic and three Palatino styles, from em 801 (96 pt) in Cambria, Segoe UI, Candara and Palatino. From there `34` in the rule becomes `32`, without exceptions.
- **Effect:** with the rule alone, 0.2% of glyphs and 3.8% of unkerned blind lines print differently.

**The table:** `quire_place::hinted` has all 41,543 exceptions from em 8 to 1000, for 45 faces. It takes 34 KB (11 KB deflated) plus 13 KB for the characters' index, and holds only numbers measured on Windows, so it works with substitute fonts. Rule and table together equal all 32,831,559 measured widths. `tools/gen-hinted-widths.py` packs it from the lab's `dw4.tsv`, which Windows takes about four minutes to produce.

**FreeType can't replace the table.** Versions 35 and 40 of its interpreter were tried with two hinting targets, plain and with 6 or 16 times the horizontal resolution, on six faces. The best setting for each face reproduced at most 71% of the exceptions, and those that found many also got 90 or more plain widths wrong. Its version 40 [ignores horizontal hinting](https://freetype.org/freetype2/docs/hinting/subpixel-hinting.html) by design, and version 35 lacks ClearType's horizontal oversampling. It would also need Word's own font files.

Fonts that weren't measured get the rule alone. OpenType fonts with PostScript outlines are among them.

## PDF numbers

- **Page coordinates** · *likely*. `u = round(round16(dot × S))` in 1/3000 inch, where `round16` rounds to 1/16, then `u × 0.024` in five significant digits. `S = 5 × h/(h − 4)`, with `h` the page size in 0.01 mm. Letter's height needs `h = 27900` instead of 27940, and A4 needs `S = 5 + 4.7288/7016` down and `5 + 4.728/4961` across. The numbers differ from exact dots by up to about 5 units over a page.
- **PDF font size for placed text** · *confirmed*. Convert the `em` in dots with the printer form's vertical scale and the same two rounds as a page coordinate. Word writes `32.064` for 32 pt and `48.024` for 48 pt on A6 landscape, and `500.11` for 500 pt on A4. `Tc` and `TJ` use this scaled size against advances that are still in printer dots: eleven 48 pt Times New Roman underscores on A5 landscape have `Tf 48.024` and `Tc −0.012`, keeping each advance at 24 pt.
- **PDF size of text with effects** · *confirmed* (391 text operations in 28 real documents; 17 others, mostly in charts, don't fit). Text with any `w14` effect (`textOutline`, also with `noFill`, `textFill`, `shadow`, `glow`, `reflection`) and text in a DrawingML group's boxes is sized from its baseline to baseline + `em`: both in sixteenths of 1/3000 inch, added, rounded, less the rounded baseline. So some lines are 0.024 pt larger: 11.064 pt at dot 687 of A4. Plain text that crosses the same rounding stays 11.04. Charts add parts of dots that aren't known yet.
- **Symbols in running text** · *confirmed* (50 documents moved towards Word, 5 became exact). Signs of Symbol and Wingdings, by `w:sym` or typed in the font, go on the line by the same rules as letters.
- **`TJ`** · *confirmed*. In single precision, sum the font's `/Widths` / 1000 and the printed advances / font size separately. When they differ by 0.003 or more, write `trunc(difference × 1000 + 0.5)` and reset both sums. Rounded `/Widths` explain most numbers; they aren't spacing.
- **`/Widths`** · *confirmed*. Classic GDI widths (`GetCharWidth32`) at an em of 1000: the design widths rounded. Calibri, Calibri Light, Aptos Narrow, Candara, Constantia, Corbel, Tahoma and Verdana are rounded to 1/64 first, so Calibri's `i` of 229.492 is 230 and its `ff` of 583.496 is 584. Word's PDFs have the plain rounding for such widths in Aptos (`G`), Arial (`л`), Cambria (`Y`), Georgia (`U`) and Trebuchet MS (`F`). Only Verdana's `i` and `l` are moved further by hinting (272, not 274). Together this gives all 86 widths that differed from plain rounding among 30,775 measured characters. `quire_place::pdf::width` has them.
- **`Tc`** · *likely*. If the first seven advances all differ from `/Widths` by the same amount within 0.01 pt, that amount is written as `Tc` and the rest as `TJ`.
- **Operations** · *confirmed*. Each starts with fresh rounding, so where a line is cut affects its numbers. Cuts are at each run (runs with the same direct formatting are joined), at tabs, breaks and objects, after a soft hyphen, before and after a hyphen, non-breaking ones included, or a row of them, every 256 characters of a run (512 in modes 11 to 14; the part of a paragraph on a new page counts afresh), and every 125 glyphs after the line's start or the last such cut. Before mode 15 there's none one character after a line's start, and the 512 count from that line. A space after a hyphen, at a run's start or on one of the last two stands alone. This gives every cut in 6,583 of 6,593 blind lines, and the next rule the other ten.
- **Backslash and trademark** · *confirmed*. Each `\` or `™` stands alone, including in a sequence of identical signs; any following spaces stand apart from the next word. `/` stays in the operation. Measured in Arial, Times New Roman, Calibri and Aptos, modes 11 and 15 (the lab's `separators.py`).
- **Leading spaces** · *confirmed*. On a line or after a tab, Word prints the initial ASCII spaces in their own operation, as it does at an in-line run start. This leaves printer advances unchanged and starts PDF rounding afresh at the first letter. In the lab's `leading_spaces.py`, one, five and thirteen spaces behave this way in all four alignments, including after an explicit line break and at the top of a new page (Arial, Calibri, Times New Roman and Aptos; modes 11, 14 and 15). Spaces inside an uninterrupted operation stay there. The cut matched in all 864 probes; in 12 tabbed lines another placement difference still moves the word.
- **Words of computed fields** · *confirmed*. The words of one field result on a line are one piece, with the ordinary cuts inside it: at hyphens, em dashes, trademarks and backslashes and after 125 glyphs. Another field, other formatting or a new line starts another piece. The punctuation batch (`field_punctuation.py`) matches all 40 cuts-by-line comparisons. Word trims or converts some spaces and shortens a long `STYLEREF` result; those are differences in the field's value.
- **Stretches** · *confirmed*. Word reads a document in stretches of whole runs, paragraph marks included, of at most 508 characters for the first and 512 for each later one. Equal-looking runs aren't joined where one stretch ends and the next begins, so there's a cut, and the 256 characters count from there. All 802 such boundaries in 903 documents come out right (`quire_place::pdf::stretches`, the lab's `stretches.py`). The paragraph mark is a space of its own.
    - **Lengths**, measured by what moves the first end: text in UTF-16 units, hidden and deleted text included. A field is its instruction and result and 3; a link the same with ` HYPERLINK "…"` as instruction, ` \l`, ` \o` and `\t` for its anchor, tooltip and frame, and ` \h` without `w:history`; a content control or equation its text and 2; a row's end 1 and its number of cells; a tab, break, picture or note mark 1; a bookmark or comment range nothing.
    - **In Quire** the DOCX reader counts them (`docx/stretch.rs`) and leaves two runs apart where a stretch starts. It stops counting where a length isn't known or saving changes it: links and references that go on past a paragraph. A start right after a bookmark counts like any other. Headers and notes aren't counted.
- **STYLEREF number switches** · *confirmed* for fields in headers. `\n` is the paragraph's label, or `0` when it has none. `\r` and `\w` put labels of its ancestors in the list before it, with nothing between: the nearest first, and only for levels that no label already there shows (after `(%3)`, a level above of `%1.%2` is enough). `\t` with any of those keeps only the punctuation of the text around the numbers: `Chapter 1:` gives `1:`, `§ C` gives `C`, `Sec. 1.2` gives `.1.2`, `(1)` stays. `\t` alone leaves the paragraph's text. A full stop at the very end is left out. An ancestor's stays before a letter or digit and goes before a bracket: `1.` and `(a)` give `1(a)` (other punctuation is taken to do the same). Measured on 1 January 2027 in 24 random three-level lists, 576 fields (`p46.py`), after three documents with six label shapes. `\r` and `\w` always gave the same, as the header is in no list; a number on a later page than its ancestors, and lists that skip a level, weren't tried.
- **Marks without width** · *confirmed* in eleven real documents. The correction of printed advances goes on across the mark of a comment, an index entry (`XE`) or a `SET` field: its run still starts an operation, but the letter before it keeps its advance. An inline picture does end a stretch.
- **Spaces in text with a border** · *confirmed*. Each group of spaces is an operation of its own, like dashes, even if the border is `none` with `w:frame="1"`, as text pasted from web pages has it: 951 of 951 spaces in seven documents, 4 of 5,600 in their other text (the lab's `bdr.py`). `none` without a frame wasn't seen.
- **Dot leaders** · *confirmed*. They stand on a grid from the page's left edge, a leader's width in whole dots apart, starting at the first grid place at or after the printed cursor (where the text before the tab ends, in whole dots — not the layout cursor, which can be a fraction of a dot past the grid place Word uses). As many complete pitches as fit before the next text. Word prints a space filling from the cursor to the first leader character, and one from the last one's end to the next text, each left out when there's no room; the spaces are operations of their own. Measured in `leaders1.docx` (36 indents crossing grid places, Arial 11) and the table-of-contents leaders of `tdf154478`, `tdf170602_exportContext` and `tdf56738`. **Cuts** · *confirmed*: a new operation starts every 32 characters of a leader, in DOC and DOCX. With that 489 of 514 long rows in 46 documents have Word's cuts, 35 before (the lab's `leader_cuts.py`). The other 25 are leaders Quire doesn't place by the measured rules; Word cuts them at 32 as well.
- **Revision IDs** · *confirmed*. Word joins neighbouring runs only if their `w:rsidR`, `w:rsidRPr` and `w:rsidDel` agree, and the 256 characters count from the cut. A missing, zero or malformed `w:rsidR` stands for the paragraph's `w:rsidRDefault`; the paragraph's own `w:rsidR` and `w:rsidRPr` don't matter. It's the same in modes 11 to 15, cells, headers, notes, links, fields and content controls (39 documents, the lab's `seams5.py`). Kerning ignores them. In a .doc the character properties `0x6816`, `0x6815` and `0x6817` hold them: with those, 185 of 209 .doc files get closer to Word and five further away.
    - **In Quire** runs, paragraphs and rows hold them (`quire_model::Sessions`), and saving writes them back. Text typed into a run gets its IDs, other new text none. The result of a field Quire works out is one run, so cuts within it are missed.
- **Editing at a field** · *confirmed* in Word. Typing at either edge of a result goes outside the field. A selection that crosses an edge takes the whole field. Backspace after a field selects it first; Delete before it removes it. Find doesn't match across an edge. Replacing just the result keeps the field.
- **Symbols** · *confirmed* in Word. A `w:sym` keeps its font and code through changes of font, size, bold, color and style, and when formatting is cleared; only the run's own font changes, which text typed beside it takes. Text set in Symbol or Wingdings changes font like any other. A private code (U+F020 to U+F0FF) typed as text becomes an empty box in Georgia or Arial. **Quire differs:** it keeps such a glyph, as a `w:sym` once its text has another font.
- **Splitting and joining paragraphs** · *confirmed* in Word. After Enter the first half's mark takes the formatting at the caret, and the second keeps the mark. Delete at a paragraph's end joins with the first's paragraph formatting and the second's mark; Backspace keeps the first's mark too. If the first is empty, both come from the second.
- **Page group** · *confirmed*. Every page is a transparency group in DeviceRGB. Without it, renderers give most letters' edges a shade up to 2 of 255 different.

- **Order** · *confirmed* in 15 real documents. A line is written in the order of its text: note numbers, field results and tab leaders at their places between the words, lines read from the right starting with the rightmost word. Underlines come after the line.

**All of this together is exact:** a page each of plain Arial, Times New Roman, Calibri and Aptos, placed by `quire_place` and written by the patched krilla without Quire's layout, has no differing pixel from Word's at 150 and 600 dpi, at 8, 9.5, 10.5, 11, 12 and 13 pt. Outlines, subsets, colour and drawing order don't stand in the way. `crates/quire-pdf/examples/placed_pages.rs` draws them and `pages.sh` in the lab compares.

## Colours

- **Tints and shades of theme colours** · *built, exact* for 2400 random and usual colours as text, 936 of them also as fills and rules. Word reckons in whole steps, 1530 (6 × 255) to a turn of hue, full saturation and white, and cuts off every remainder. With `max`, `min` and `d` of the channels and `sum = max + min`:
    - Hue: `(g − b) × 255 / d` if red is largest, `510 + (b − r) × 255 / d` for green, `1020 + (r − g) × 255 / d` for blue, cut towards zero. Saturation: `1530 d / min(sum, 510 − sum)`.
    - Lightness: `L = 3 sum × k / 255`, plus `1530 − 6k` for a tint, with `k` of `themeTint` or `themeShade`. `FF` changes nothing.
    - `high = L + L S / 1530`, or `L + S − L S / 1530` above half. `low = 2L − high`. Channels between them are `low + (high − low) × h / 255`. Each is divided by 6 at the end.
- **DrawingML colour changes** (`a:` in shapes and charts, `w14:` in text effects) · *built, exact* for 500 fills. The colour is linear light, rounded to 1/100,000 before the first and after the last change; only then does it become 8 bits again, rounded. `tint` and `shade` scale the light, up to white or down to black. `lumMod` and `lumOff` change the lightness of the sRGB colour with hue and saturation kept. `satMod` moves each sRGB channel away from the lightness by its factor, past full saturation, and cuts off at the end.
- **Percent shadings** · *built, exact* for 24 patterns and 360 colour pairs: each channel of the fill moves towards the pattern's colour by its share, rounded with halves up. So a tenth of black on white is 229 and of white on black 26.
- **Links in DOC files** · *built*, from 27 web documents. They look as their own runs say, mostly through the Hyperlink character style (built-in style 85, whatever its name). A link gets no colour of its own. In a table of contents that style isn't applied, as in DOCX, whatever ID it has there and from the first entry on.
- **Shadows** (`w:shadow`) · *built*, from five real documents. Each letter is written twice, first in C0C0C0 and then in its colour. The grey one is to the right and below by a 24th of the letters' printed size in dots, rounded: 2 dots at 7 pt, 3 at 8 and 10, 4 at 11, 5 at 14 to 15, 6 at 18, 13 at 36. Small capitals go by their own size.

## Compatibility modes

One set of rules covers modes 11, 12, 14 and 15. Only rules 3, 7, 16 and 17 and how often a long run is cut depend on the mode.

- **East Asian letters and punctuation** · *confirmed in six fonts at 10.5 to 16 pt, modes 11 and 15*. They take the same rounding as other letters, from a printed em. 10.5 pt letters stand at 0, 88, 176, 263, 351 and 438 dots. Squeezed punctuation starts from what it has left, and justified letters from what they were widened to. A line whose last mark is squeezed or hangs over the margin ends where layout put it, not on the margin. In six real documents that took the exact letters from 388 to 7,391 of 10,035. Not measured: letter spacing and the character grid.
- **Latin letters and digits in East Asian fonts** follow the same rules. The room between them and East Asian letters (a quarter em) belongs to the letter before it: to its exact width, and rounded to its starting one (in 15 real documents 3,137 wrong advances became 2,853).
- **Set widths (`w:w`)**: the face's `xAvgCharWidth` in whole dots, times the percentage, cut to whole dots, is the printed width. A letter starts from its normal starting width times the ratio of the two, rounded (157,000 letters in 8 documents, 231 off). Kerned runs round the exact scaled width.
- **Right-to-left paragraphs** count from the right edge of the column, rounded on the page, plus one dot: everything mirrored is a dot further right.

## Unexplained

- **No-break spaces in justified lines** usually keep their own width, but in some documents they stretch like the others. In ten copies of one such document, each with one thing changed, they stopped only in mode 15 and when the default `w:rFonts` named `minorHAnsi` instead of `minorEastAsia` as `eastAsiaTheme`. `w:useFELayout`, the run's East Asian font and `w:lang` made no difference there, nor did the setting and the font in 96 lines of a document without that theme font. Of four such spaces in real documents with `minorEastAsia` before mode 15, three stretch and one, in a run of its own on a line with very wide spaces, doesn't. Quire never stretches them.
- **Tahoma's old `kern` table** in justified lines: in about 1% every space is narrower than predicted by the same amount, 1 to 12 dots. A hyphen before a kerned letter can be a dot off.
- **Column edges on an exact half dot in mode 15** (1 in 12 for arbitrary twips): 13 of 19 are right, the others one dot off. No sum of rounded widths, spaces and margins gave more than 15. In older modes all 51 are right.
- **`TJ` numbers for wide gaps** (over 1.9 em) are sometimes one unit (0.001 em) off. Glyphs don't move.
- **Other marks:** raised, lowered, superscript and subscript text under a line or highlight; thick, dotted, dashed, wavy and words-only underlines; character shading; marks across tabs. One trial line of each was printed: a line under superscript stays at the normal height, one under subscript is a separate, thinner bar, and a highlight covers the whole line's height.
- **Page scale** for paper other than Letter, Legal and A4.
- **Where stretches start in headers and notes.** Their first one isn't 508 long.
- **Squeezing at the limit.** One line was squeezed at 50.02% of the stretch.

## What a layout engine needs

- **Two results per line.** Exact widths decide breaks, heights and alignment space. Device positions come from a separate step that knows the resolution. Don't feed printed widths back into layout.
- **Units.** Exact font units × size in 64-bit floats, or integers of at least 1/1024 twip. A 32-bit float in points is too coarse for the ties above. Line heights are whole numbers of 1/4096 pt and add up exactly over the page.
- **Per glyph:** ID, character cluster, exact shaped advance, whole-dot advance.
- **Per line:** exact top, space before, ascent with gap, descent, extra and space after, kept apart; the exact width; printed start and baseline in dots; and whether it was squeezed or justified.
- **Per run:** nominal size, and em in dots for the device.
- **The correction runs over a line**, across runs and fonts, after alignment is known. It can't be done per run or cached per word.
- **How much it matters:** a printed glyph starts at most 2.9 dots (0.35 pt) from its exact position, 0.5 dots in the median. Drawing exact advances therefore misses most glyphs by more than 0.02 pt.
- **Hinted advances:** the rule and small table [above](#hinted-widths).

## Picking a font

Picking a font replaces the names and theme references of `w:ascii` and `w:hAnsi`. It replaces `w:cs` only if the font has a code page for Hebrew, Arabic or Thai (OS/2 bits 5, 6 and 16), and `w:eastAsia` only if it has one for Chinese, Japanese or Korean (bits 17 to 21). Otherwise those keep what they had. `w:hint` stays.

This held for all 15 fonts compared by their files. The first time a session uses a font, Word often doesn't know its scripts yet and leaves `w:cs` and `w:eastAsia` alone; Quire follows what it does from then on. The Font dialog never changes `w:cs` when only its Latin font is picked. Other formatting keeps all theme references, and a picked colour replaces only its own.
