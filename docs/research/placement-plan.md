# Placement plan

How to put [Word's printer grid](word-text.md) into Quire: step 3 of the architecture decision, and what step 2 has to prepare. `crates/quire-place` has the rules and equals the measured model. Steps 1 to 4 [below](#landing-in-steps) are done.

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

- `printed_transform` and `expanded_text` (`quire-pdf/src/lib.rs`), once scaled text is measured. Until then they apply only to scaled text.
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

- **Zoom:** draw at `dots × 0.12 × zoom`, never rounding to screen pixels per glyph. Letters keep the PDF's proportions at every zoom.
- **Use `El::glyph_run`** with `unhinted(false).subpixel_y(false)`, and the same font file as ordinary text. Its defaults draw letters differently. It takes glyph IDs and positions, so ligatures work too. The pinned Rune has it since 29 December 2026.
- **Already used** for vowel marks and spaced Arabic (`placed_letters` in `crates/quire-rune`), which Rune's own shaper gets wrong. It asks layout for the PDF's glyphs again; once `ParaLayout` stores them, that second shaping and its cache can go.
- **Baseline:** ordinary text rounds its ascent to whole screen pixels and then the position; `glyph_run` rounds once. So the two can be one screen pixel apart (at 100% they agreed in the test). Switch whole lines, or round the ascent the same way with `WindowHandle::scale`.
- **Slant and bold for fonts without them** aren't automatic: pass `skew_x` and `fake_bold` from `GlyphRunOut`.
- **Spelling marks** can't be attached to a glyph run. Draw them on their own.
- **Cursor, selection and clicks** use sums of the same printed advances. Between dots nothing snaps: positions inside a ligature are divided evenly, and a click picks the nearer edge.
- **Typing** may move letters earlier in the same line by a dot (0.16 px at 100%), as in Word's print. Check that it isn't visible as shimmer.
- **Substitute fonts:** the letter's own shape is drawn in Word's advance.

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
- **Gain:** the PDF and screen stop shaping text a second time.

## Landing in steps

Each step passes the merge gate and the bench, and leaves the editor working.

1. **Store more, change nothing:** glyph IDs and separate vertical parts in `ParaLayout`.
2. **Integer units in line breaking,** converted to points at its edge. List every line that breaks differently.
3. **Baselines in dots,** in PDF and screen together. Vertical errors are easiest to judge alone.
4. **Printed advances in the PDF,** through `quire_pdf::placed`. Goal: the four plain pages in `PLAN.md` have no differing pixels.
5. **Cursor and selection from printed advances,** together with `glyph_run` on screen. Then delete the second shaping.
6. **Page and table units** (step 4 of the decision).

**Done, steps 1 to 4.** The four plain pages have no differing pixel at 150 and 600 dpi at six sizes, from DOCX through `quire-cli pdf`. What differs from the plan above:

- **Heights** are `f32` points that are always whole 1/4096 pt, not `i32`.
- **Printed positions aren't stored.** `quire_layout::print::Printer` works out a line's letters when its page is drawn, and `ParaPlace::baseline`, `highlight` and `printed_box` its vertical places. Layout costs nothing extra. Step 5 can use both.
- **The 0.75 pt slack in `build_frags`** stays until step 5, since the screen needs it.
- **Drawn the old way:** other scripts, East Asian and symbol fonts, scaled, turned or outlined text, made-up bold and italic, character shading, raised or lowered underlines, and thick, dotted, dashed and wavy ones.

**Still open:**

- **Cuts between equal-looking runs** need the model to keep where runs met in the file (`quire_place::pdf::stretches`).
- **Keep with next:** chains longer than a page, and mixes of keep settings, end the page elsewhere than Word in 90 of 1,478 lab documents. `quire_place::pages::paginate` has them right; `flow.rs` still has its own rules.
- **Table cells** are placed by the text's own rules, but their edges aren't measured.
- What [word-text.md](word-text.md#unexplained) lists as unexplained.

## Risks

- **Rules tuned to unrounded output** will shift at steps 3 and 4. Expect tests to fail that were never exact.
- **Tables and frames** may round their left edge differently. Margins, indents and columns (`quire_place::column`) are measured.
- **Page breaks** are measured for plain text only. Footnotes, tables, floating objects, `contextualSpacing` and the document grid aren't.
- **Remaining model errors:** 1–2% of justified lines by one dot between two letters.
