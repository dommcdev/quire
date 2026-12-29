# Placement plan

How to put [Word's printer grid](word-text.md) into Quire: step 3 of the architecture decision, and what step 2 has to prepare. `crates/quire-place` has the rules and equals the measured model. Nothing uses it yet.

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

**The display list** then hands out glyph runs: font, em, first position, glyphs with advances, and the text for copying. PDF and screen draw those and never shape. `Frag` stays for underlines, highlights and borders, with edges from the same dots.

**This removes:**

- `printed_transform` and `expanded_text` (`quire-pdf/src/lib.rs`), once scaled text is measured. Until then they apply only to scaled text.
- The 0.75 pt slack in `build_frags` (`para.rs:2265`). Fragments break on style and direction only.
- Shaping in `text_across` and `frag_marked`.

## Units

**Use `i32` in 1/1024 twip for widths and heights.** A half-point size times a 2048-unit font's advance is always a whole number of them, so sums are exact. All 12,014 blind lines come out the same with integers. The range is ±1,456 inches; use `i64` for sums over a document.

| Now `f32` points | Becomes |
| --- | --- |
| `Cluster.adv`, `gap`, `squeeze`, `reach`; `xs`, `advs`; line widths | `i32` 1/1024 twip |
| `LineBox` heights; the page cursor in `flow.rs`; table row heights | `i32` 1/1024 twip |
| Indents, tabs, margins, spacing | the model's twips × 1024 |
| Drawings, equations, hit-test results | `f32` points, converted at the edge |

Fonts with 1000 units per em don't give whole numbers. Word's rounding there isn't measured; round each advance to the nearest unit.

**Tolerances:** `TEXT_FIT_EPS` becomes 2 units, which is what Word allows. The 0.01 and 0.001 pt page-fit tolerances go in step 4, each tested on its own. The 0.01 pt comparisons in `build_frags` become "not equal".

## PDF

- **Size:** `em × 0.12` pt, so 11 pt is written as 11.04.
- **Positions, `TJ`, `Tc`:** `quire_place::pdf` gives Word's exact numbers.
- **krilla writes them** with the patch in `vendor/`, through `quire_pdf::placed`. Four plain pages at six sizes have no differing pixel from Word's. Ordinary text can stay on the old path in the same file. A font used by both needs the same whole `/Widths`.
- **Page group:** turn on `with_rgb_group` for every page once text is placed. It changes the shade of nearly every letter's edge, so compare old and new output without it.
- **Page scale:** the coordinates include Word's scale, slightly over 5 units a dot. Letter, Legal and A4 are measured. For other sizes the general formula may be off by one unit of 0.024 pt.
- **Shapes and borders** keep today's coordinates until measured. Text may sit up to 0.12 pt from them.

## Screen

- **Zoom:** draw at `dots × 0.12 × zoom`, never rounding to screen pixels per glyph. Letters keep the PDF's proportions at every zoom.
- **Rune has no public call for drawing placed glyphs** at the pinned revision; it shapes the text it's given. It needs one: font, size, glyph IDs, positions. This is the largest unknown. Until then, draw one text element per word at its printed start; the drift inside a word is a dot or two.
- **Cursor, selection and clicks** use sums of the same printed advances. Between dots nothing snaps: positions inside a ligature are divided evenly, and a click picks the nearer edge.
- **Typing** may move letters earlier in the same line by a dot (0.16 px at 100%), as in Word's print. Check that it isn't visible as shimmer.
- **Substitute fonts:** the letter's own shape is drawn in Word's advance.

## Text that isn't measured

Each run is either *placed* or *plain*. Plain runs keep exact advances; each glyph edge is rounded to a dot, so errors never add up. Lines still share one baseline rule.

| Text | Default |
| --- | --- |
| Latin, Greek, Cyrillic, horizontal | Placed |
| Tabs in left-aligned lines | Placed, by the measured rule: each piece on its own |
| Other tabs, inline objects | Text on each side is placed as its own piece, starting at its exact edge rounded to a dot |
| Letter-spaced | Placed, with the trial rule in `word-text.md` (92% of lines exact) |
| Scaled | Plain, with today's PDF correction |
| Arabic, Hebrew, East Asian, Indic | Plain, whole clusters |
| Vertical text, equations, ruby | As today |

One unmeasured run makes its line's justification plain.

## Speed and memory

Measured on the 208-page bench document (695,000 characters): full layout 156 ms, typing 1.7 ms.

- **Time:** placement takes 4–5 ns a glyph, so about 3.5 ms for everything and a few microseconds for the paragraph being typed. Baselines add one rounding per line. Looking up starting advances is extra: cache them per font and em.
- **Memory:** 10 bytes a glyph, about 7 MB. It could be placed only for pages that are drawn.
- **Gain:** the PDF and screen stop shaping text a second time.

## Landing in steps

Each step passes the merge gate and the bench, and leaves the editor working.

1. **Store more, change nothing:** glyph IDs and separate vertical parts in `ParaLayout`.
2. **Integer units in line breaking,** converted to points at its edge. List every line that breaks differently.
3. **Baselines in dots,** in PDF and screen together. Vertical errors are easiest to judge alone.
4. **Printed advances in the PDF,** through `quire_pdf::placed`. Goal: the four plain pages in `PLAN.md` have no differing pixels.
5. **Cursor and selection from printed advances,** at the same time as the screen's per-word drawing.
6. **Placed glyphs on screen,** after Rune can draw them. Then delete the second shaping.
7. **Page and table units** (step 4 of the decision).

## Risks

- **Rules tuned to unrounded output** will shift at steps 3 and 4. Expect tests to fail that were never exact.
- **Tables, frames and columns** may round their left edge differently from margins. Only margins and indents are measured.
- **Page breaks** weren't part of the measurements.
- **Remaining model errors:** about 0.5% of baselines by one dot, mostly at exact heights nobody types by hand, and 1–2% of justified lines by one dot between two letters.
