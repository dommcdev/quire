# Placement plan

How to put [Word's printer grid](word-text.md) into Quire: step 3 of the architecture decision, and what step 2 has to prepare. `crates/quire-place` has the rules and equals the measured model. Steps 1 to 5 [below](#landing-in-steps) are done.

## What changes hands

Layout decides lines, heights and pages from exact widths, as now. Placement then takes each finished line and returns whole dots (1/600 inch). Nothing flows back.

**`ParaLayout` keeps, per paragraph (cached):**

| New | Per | Type |
| --- | --- | --- |
| Glyph ID, first cluster, printed advance | glyph | `u32`, `u32`, `i16` |
| Printed offset from the text edge | line | `i32` |
| Space before, ascent, added space, descent, extra | line | whole 1/1024 twips |
| Printed em | style | `i32` |

Advances depend only on the line's width and indents, so they stay valid when a paragraph moves. **Baselines depend on where the line lands on the page**, so `ParaPlace` gets one `i32` per line when pages are built, and the text edge as `dots(column left)`.

**The display list** then hands out glyph runs: font, em, first position, glyphs with advances, and the text for copying. PDF and screen draw those and never shape. `Frag` stays for borders. Underlines, strikethrough and highlights are bars in whole dots from `quire_place::marks`, with the text's own coordinates; they need each run's `post`, `OS/2` and `VDMX` values.

**This removes:**

- `printed_transform` (`quire-pdf/src/lib.rs`), for scaled text that still has no places (East Asian letters, effects). `expanded_text` is gone.
- The 0.75 pt slack in `build_frags` (`para.rs:2265`). Fragments break on style and direction only.
- Shaping in `text_across` and `frag_marked`.

## Units

**Use `i32` in 1/1024 twip for widths** and `i32` in 1/4096 pt for heights and vertical positions, as Word does. Keep them apart: 1 pt is 20,480 of the first and 4,096 of the second. A half-point size times a 2048-unit font's advance is always a whole number of them, so sums are exact. All 12,014 blind lines come out the same with integers. The range is ±1,456 inches; use `i64` for sums over a document.

| Now `f32` points | Becomes |
| --- | --- |
| `Cluster.adv`, `gap`, `squeeze`, `reach`; `xs`, `advs`; line widths | `i32` 1/1024 twip |
| `LineBox` heights; the page cursor in `flow.rs`; table row heights | `i32` 1/4096 pt, each line rounded once |
| Indents, tabs, side margins | the model's twips × 1024 |
| Top and bottom margins, paragraph spacing | twips × 204.8, rounded |
| Drawings, equations, hit-test results | `f32` points, converted at the edge |

Fonts with 1000 units per em don't give whole numbers. Word's rounding there isn't measured; round each advance to the nearest unit.

**Tolerances:** `TEXT_FIT_EPS` becomes 2 units, which is what Word allows. The 0.01 and 0.001 pt page-fit tolerances go too: Word has none, and `quire_place::pages::paginate` shows the rule. Test each on its own. The 0.01 pt comparisons in `build_frags` become "not equal".

## PDF

- **Size:** `em × 0.12` pt, so 11 pt is written as 11.04.
- **Positions, `TJ`, `Tc`:** `quire_place::pdf` gives Word's exact numbers.
- **krilla writes them** with the patch in `vendor/`, through `quire_pdf::placed`. Four plain pages at six sizes have no differing pixel from Word's. Ordinary text can stay on the old path in the same file. A font used by both needs the same whole `/Widths`.
- **Page group:** turn on `with_rgb_group` for every page once text is placed. It changes the shade of nearly every letter's edge, so compare old and new output without it.
- **Page scale:** the coordinates include Word's scale, slightly over 5 units a dot. Letter, Legal and A4 are measured. For other sizes the general formula may be off by one unit of 0.024 pt.
- **Underlines, strikethrough and highlights:** filled rectangles, left and bottom edges from `pdf::Page` like text. Highlights before the text, the others after it.
- **Shapes and borders** keep today's coordinates until measured. Text may sit up to 0.12 pt from them.

## Screen

Pages are drawn with layout's glyphs through Rune's `El::glyph_run`; Rune shapes no document text.

- **Placed letters** come from `ParaLayout::printed`, which works out a line once and keeps it. They're drawn at `dots × 0.12 × zoom`, never rounded to screen pixels one by one, so they keep the PDF's proportions at every zoom.
- **Everything else** (labels, tab leaders, other scripts, turned, stretched or outlined text) uses the PDF's glyphs from `Shaper::glyph_runs`, kept by text and style (`Letters` in `crates/quire-rune`).
- **`unhinted(false).subpixel_y(false)`** makes them look like Rune's own text. The baseline snaps to whole screen pixels.
- **Highlights, underlines and strikethrough** of placed letters are the PDF's bars (`ParaPlace::highlights` and `rules`). Spelling marks are drawn on their own, as Rune draws its waves.
- **Cursor, selection, clicks, comments and find marks** use `ParaPlace::span`: the printed edges, or the exact ones of text that isn't placed. Positions inside a ligature are divided evenly.
- **Typing** didn't move any letter before the cursor in left-aligned lines of four fonts. Justified and centred lines spread again, as they always did.

**Screen and PDF aren't always on the same dot.** The screen is on the printer's dots. Word's PDF numbers, which Quire writes too, aren't quite: `TJ` leaves out gaps under 0.003 em and rounds the others, so letters drift to the left along a text operation. In 84,000 letters the largest distance was 1.4 dots (0.2 screen pixels at 100%).

Measured on a page of 50 lines and about 4,500 letters (Arial, Times New Roman, Calibri and Aptos), CPU time per frame:

| | First frame | Rebuilt | Scrolled | Pixels |
| --- | --- | --- | --- | --- |
| Ordinary text | 3.3–5.5 ms | 0.05 ms | 0.7 ms | |
| Spacing per letter, old Rune | 6.7–8.7 ms | 0.24 ms | 1.2 ms | the same as placed glyphs, at 1×, 1.25×, 1.5× and 2× |
| Placed glyphs, old Rune with a 27-line patch | 3.3–5.5 ms | 0.5 ms | 0.7 ms | the same as ordinary text at ordinary positions |
| `glyph_run`, newer Rune (`7005ae376a`) | 1.8–3.4 ms | 0.1 ms | 0.6 ms | the same as ordinary text at ordinary positions |

"The same" has one exception: a letter exactly between two subpixel steps can fall to either side. Colour and clipping are covered.

Checked again in the pinned Rune (`bbbf8f0d`) with twelve texts in regular, bold, italic and bold italic, at 1×, 1.25×, 1.5× and 2×, against ordinary text:

| Text | Result |
| --- | --- |
| Arial, Times New Roman, Calibri, Cambria and Aptos, with ligatures, in all four styles; Greek, Cyrillic, Vietnamese | Same pixels, apart from the baseline |
| Devanagari, Thai, Japanese in regular and bold | Same pixels, apart from the baseline |
| Hebrew, Arabic | Same places; edges differ where letters touch or fall between two steps |
| Slanted by Rune (fonts without italics) | Same places; edges differ even with Rune's own 14° |

## Text that isn't measured

Each run is either *placed* or *plain*. Plain runs keep exact advances; each glyph edge is rounded to a dot, so errors never add up. Lines still share one baseline rule.

| Text | Default |
| --- | --- |
| Latin, Greek, Cyrillic, horizontal | Placed |
| Tabs in left-aligned lines | Placed, by the measured rule: each piece on its own |
| Other tabs, inline objects | Text on each side is placed as its own piece, starting at its exact edge rounded to a dot |
| Letter-spaced | Placed, with `quire_place::letter_spacing` added to each character. Shape it without ligatures |
| Underlined, struck, highlighted | Placed; dotted, dashed, thick and wavy lines keep today's patterns at the single line's place |
| Scaled | Plain, with today's PDF correction |
| Arabic, Hebrew, East Asian, Indic | Plain, whole clusters |
| Vertical text, equations, ruby | As today |

**Line heights with several fonts** need the tallest single run as well as the largest ascent and descent (`LineBox::new`).

One unmeasured run makes its line's justification plain.

## Speed and memory

Measured on the 208-page bench document (695,000 characters): full layout 156 ms, typing 1.7 ms.

- **Time:** placement takes 4–5 ns a glyph, so about 3.5 ms for everything and a few microseconds for the paragraph being typed. Baselines add one rounding per line. Looking up starting advances (`quire_place::hinted`: a rule and 41,543 exceptions in 34 KB) is extra: cache them per font and em.
- **Memory:** 10 bytes a glyph, about 7 MB. It could be placed only for pages that are drawn.
- **Gain:** neither the PDF nor the screen shapes placed text a second time.

## Landing in steps

Each step passes the merge gate and the bench, and leaves the editor working.

1. **Store more, change nothing:** glyph IDs and separate vertical parts in `ParaLayout`.
2. **Integer units in line breaking,** converted to points at its edge. List every line that breaks differently.
3. **Baselines in dots,** in PDF and screen together. Vertical errors are easiest to judge alone.
4. **Printed advances in the PDF,** through `quire_pdf::placed`. Goal: the four plain pages in `PLAN.md` have no differing pixels.
5. **Cursor and selection from printed advances,** together with `glyph_run` on screen.
6. **Page and table units** (step 4 of the decision).

**Done, steps 1 to 5, and page ends and units of step 6.** The four plain pages have no differing pixel at 150 and 600 dpi at six sizes, from DOCX through `quire-cli pdf`. What differs from the plan above:

- **Heights** are `f32` points that are always whole 1/4096 pt, not `i32`.
- **Printed positions aren't part of layout.** `quire_layout::print::Printer` works out a line's letters when they're first needed, and `ParaPlace::baseline`, `highlight` and `printed_box` its vertical places. Layout costs nothing extra. The screen keeps its lines; the PDF doesn't.
- **Drawn the old way:** other scripts, East Asian and symbol fonts, scaled, turned or outlined text, made-up bold and italic, character shading, raised or lowered underlines, and thick, dotted, dashed and wavy ones.

**Still open:**

- **Table cells.** Rows and cells are in whole 1/4096 pt like pages and paragraphs: each margin, least height and cell spacing is rounded by itself, then added. Where their edges go isn't measured.
- What [word-text.md](word-text.md#unexplained) lists as unexplained.

## Old tolerances

Each was tried without on all visible references once heights were whole units. Gone, as nothing got worse: 0.01 pt for heights, the page's end and tab stops; 0.05 to 1 pt around wrapped objects, tables beside them, columns and drop caps; the hyphenation limit of 0.418 word widths (the measured rule for whole words covers it); the least line spacing of 0.06 (Word sets `w:line="14"` as 14/240); 0.28 em for the space after a list label (it's the font's own).

**Kept, as they stand for something:** 0.0001 pt past a line's edge (measured in Word); rounding points to the twips or font units they come from (`f32` loses a little); the side room of cut-off text frames (measured in Word).

**In doubt:**

- 0.05 pt more width for text boxes without wrapping, and 0.5 pt before a shape grows to its text: some documents get closer without, others further away.
- 0.25 pt in the least width of an autofit column: ten documents get further away without, three closer.
- 1 pt for what counts as a row's bottom edge when a page break parts it: one document gets much worse without.
- 12 pt for the height of objects in notes that go on to the next page, and 0.82 em for old drop caps' baseline: no reference shows them.
- Rise and size of raised and lowered text in Palatino Linotype, Arial Narrow, Century Gothic, Corbel, Consolas and fonts without their own numbers: estimates, not the fonts' metrics.

## What still differs

After phase 2, 253 of 2,247 real documents are exact. Of the other 1,994, by what differs in them (most have several):

| Difference | Documents | The only one in |
|---|---|---|
| Letters along the line | 1,273 | 155 |
| Table lines and fills | 1,221 | 195 |
| Line heights and baselines | 913 | 21 |
| Fonts, sizes and glyphs | 864 | 55 |
| Images and shapes | 842 | 137 |
| Line and page breaks | 157 | 0 |
| Only pixels, or unsorted | 46 | 46 |

Four have another number of pages. In 192, Word draws a character in Symbol that Quire draws in Arial. Word parts text in about 95,000 places where Quire doesn't, 67,000 of them beside a character outside ASCII, in 404 documents; the rule isn't measured.

## Risks

- **Rules tuned to unrounded output** will shift at steps 3 and 4. Expect tests to fail that were never exact.
- **Tables and frames** may round their left edge differently. Margins, indents and columns (`quire_place::column`) are measured.
- **Page breaks** are measured for plain text only. Footnotes, tables, floating objects, `contextualSpacing` and the document grid aren't.
- **Remaining model errors:** 1–2% of justified lines by one dot between two letters.
