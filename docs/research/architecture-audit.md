# Architecture audit

Can the current layout code become exact, or does its core need replacing? This audit read the layout, font, PDF and screen code at `d4bd7e2`. It also ran experiments in a scratch copy, against the test suite and the 11,532 saved Word cases in the regression corpus. No code was changed here. Paths are under `crates/`; `flow.rs`, `table.rs`, `para.rs`, `shape.rs`, `fonts.rs`, `metric_override.rs` and `lib.rs` are in `quire-layout/src/` unless noted.

## Recommendation

**Replace the text and line core, and keep the rest (option B).** Do it behind the existing `ParaLayout` interface, in the order given below. The document model, file formats, page and table rules, caches and measured cases all stay.

Page and table rules are mostly right: they reproduce Word's choice of line and page in 94.8% of the saved cases. Exact positions are where Quire falls short. Of 1.08 million letters on the right page and in the right order, 42% are within half a printer dot (0.06 pt) of Word across, 64% down, and only 27% both.

## What is sound

- **One layout for screen and PDF.** Both draw the same `DocLayout` (`lib.rs`), so lines and pages always agree.
- **The model keeps Word's own units**: twips, half-points and EMUs.
- **The rules are mostly general.** In a random sample of 60 of the 383 "measured in Word" comments in the four main files, about 50 describe how a feature works, about 8 a narrow combination, and 1 a list of fonts. 17 depend on the Word version, as Word itself does.
- **Binary DOC files share the layout.** The reader turns their differences into model settings; layout has no separate path for them.
- **The saved Word cases** can judge any replacement, whatever happens to the unit tests.

## What is wrong or fragile

Ranked by how much each blocks exact output.

### 1. There is no layout unit, so rounding is scattered

The model's integers become `f32` points at once (`quire-model/src/units.rs`), and stay unrounded through shaping, breaking and paging into the PDF. Word's positions are discrete: in the saved PDFs, 96% of baselines fall on just four offsets from a 600 dpi grid, where unrounded positions would spread evenly.

Quire rounds only where a measurement forced it to, at about 17 places and in 9 different units (see the appendix).

| Experiment | Saved cases lost | New test failures |
|---|---|---|
| Line heights to 1/4096 pt | 0 | 0 |
| Line heights to whole twips | 20 | 3 |
| Line heights to 600 dpi | 908 | 38 |
| Font size to 600 dpi, used for fitting | 1,813 | 52 |
| Letter widths to 600 dpi, used for fitting | 1,160 | 39 |
| Letter widths plus 0.0001 pt each | 193 | 5 |
| General tolerance of 0.01 pt set to 0 | 31 | 28 |

- **Rounding everything to printer dots is wrong.** The losses suggest that Word fits text in finer units and rounds later, when it places the output. The design needs both steps. Rounding Quire's finished positions to 600 dpi only raises exact baselines (within 0.03 pt) from 38% to 49%, so the grid's origin and the rounding of each step matter too.
- **Line fitting is at the limit of `f32`.** The tolerance is 0.0001 pt (`TEXT_FIT_EPS`, `para.rs:447`). Summing a line's widths in `f32` is off by more than that on 31% of 5,081 test lines (0.0005 pt at worst). A word that just fits can go either way.
- **The same question has different tolerances.** Whether a line fits a page allows 0.01 pt when checking what to keep together (`flow.rs:5518`) but 0.001 pt when placing it (`flow.rs:6036`). The comment there reports a 0.002 pt overrun that moved a line in Word.

### 2. Installing the real font turns some of Word's rules off

`DrawStyle.metrics` holds a font's name only while another font stands in for it (`key_for`, `metric_override.rs:10`). It is used both to replace widths and to decide which of Word's rules apply. With the real font installed it is empty, so rules about that font stop applying. `shape.rs` reads it in over 30 places.

As a result, the same document lays out differently with and without the fonts: 389 of the saved cases change result, and 11 tests fail only with real fonts (causes in the appendix).

All eleven point to Quire errors. Only the two in `symbol_glyph_ink` also assume a stand-in. The Symbol error matters most, because Symbol is a common bullet font: a "•" in 11 pt Symbol text makes a line 14.7 pt high with the real font and 15.5 pt with a stand-in.

The tables themselves are mostly good (see the appendix).

**What this means for the design:** a font needs two separate parts. One is its *identity*: the name Word would use, with its widths, heights, kerning, coverage and rules. The other is the *face that draws it*. Layout should only ever ask the identity. An installed font and a table are then two sources for the same answers, which can be tested against each other on any machine with the fonts.

### 3. Positions are worked out again when drawing

Layout stores a position for every letter, but the output only gets the start of each fragment, and each renderer shapes the text again. `build_frags` (`para.rs:2264`) allows a letter to be up to 0.75 pt from where layout put it before it starts a new fragment.

The PDF then applies the font tables and corrections of its own (`printed_transform`, `expanded_text`, `quire-pdf/src/lib.rs:23–50`). The screen (`frag_marked`, `quire-rune/src/lib.rs:181`) applies neither, and draws the stand-in's own widths.

In the PDF this costs little today: in four sets of saved cases (718,000 letters), 0.1% were more than 0.06 pt from their layout position, or 0.3% with real fonts. The screen is worse. Drawing the same letters without the font tables, as the screen does, moves 33% of them by more than 0.06 pt, or 8.5% with real fonts. That figure is an estimate made in the PDF code, not measured on screen. Exact output needs one rounding of letter positions that both renderers share.

### 4. Text in the body and elsewhere takes different paths

Body text goes through `Paginator::place_para` (776 lines, `flow.rs:5587`). Cells, headers, notes and text boxes use `layout_unpaged_pass` (408 lines, `flow.rs:2563`), with its own spacing, wrapping and table placement. Floating tables are placed in three separate ways. Table contents are laid out before pages are known and cut up afterwards.

This is a likely reason combinations go wrong, though no failure was traced to it here: mixed page cases match in 64% and mixed table cases in 54%, against 99–100% in most experiments on one feature. The sizes add to the risk: `break_lines_wrapped` is 1,169 lines, `layout_table_inner` 1,056, `shape` 1,029.

Settings passed on the side (`Engine.in_cell`, `decimal_room`, `shaper.vertical`) are easy to miss. The rule for "older than Word 2013" is written out in six places.

### 5. Some rules look like corrections for a missing unit

- Rotated cell text is rounded up to a twip less 0.01, plus 0.3 pt "whatever the text" (`table.rs:2391`).
- 0.06 pt, half a printer dot, is added on each side of a frame (`flow.rs:978`).
- Raised and lowered text rounds through half-points, printer dots and `VDMX` corrections for each font (`shape.rs:518–580`, `script_hints.rs`). Ordinary text has none of this.

These should be tried again without the correction once the core has a unit. Most of the rest shouldn't change. Few rules outside the font code name a font.

## Tests

There are 941 layout tests in 414 files; 398 of the files mention Word. Of 793 checks with a tolerance, 16% allow 0.01 pt or less, 45% up to 0.1 pt, and 38% more than that. 1,072 more compare exactly, mostly line and page counts.

- **They survive finer rounding well** (no failures at 1/4096 pt) and break at coarse rounding (3 at whole twips, 38–52 at 600 dpi).
- **They can't show that output is exact.** A 0.1 pt tolerance is nearly a whole printer dot. The saved cases allow 0.75 pt across and 0.4 pt down, so "same" there means the same line and page, not the same place.
- **Many depend on the font tables.** With the tables off, 47 more fail with the real fonts and 61 more without.
- **Few seem to merely record Quire's output:** 16 files don't mention Word, and some of those test caching or editing. The rest weren't checked against their original measurements.

## Speed

On the synthetic 208-page document, an edit reshapes one paragraph. The rest is paging again from cached paragraphs. The bench gave 5.6 ms per edit here on a busy machine, against 1.7 ms measured before.

- Shaped paragraphs and broken lines are cached separately (`ShapeKey`, `BreakKey`, `lib.rs:855`, `:918`), so typing costs one paragraph.
- `layout_upto` shows the first pages after 9 ms, before the rest is ready.

At risk in a change: storing every letter's position for drawing (memory and drawing time on large files), and looking up widths through a slower font interface. Both need the bench as a gate at each step.

## Options

| | A. Targeted corrections | B. New text and line core | C. Larger rebuild |
|---|---|---|---|
| **Scope** | Font name kept with real fonts; `VDMX`; `f64` sums; one fit tolerance; missing roundings one by one | `shape.rs` metrics, `para.rs`, `fonts.rs`, `metric_override.rs` and their tables; text drawing in PDF and screen; unit changes at the edges of `flow.rs` and `table.rs` | B, plus one flow for body, cells, notes and boxes: all of `flow.rs` and `table.rs` |
| **Size** | About 6 files | About 10 files, 8,000 lines of code besides tables | About 20,000 lines |
| **Kept** | Everything | Model, formats, page and table rules, editing, caches | Model, formats, tests |
| **Rechecking** | Existing tests | Line rules (about 60 comments in `para.rs`, 50 in `shape.rs`) one by one; everything else by the saved cases | All 383 rules |
| **Main risk** | Each rounding found adds another exception; 27% may rise only slowly | Rules tuned to the old rounding all shift at once | Long time without visible gain; lost rules |

### How option B lands

The editor works after every step, and each step has to keep the saved cases.

1. **Separate font identity from the drawing face.** Fixes section 2 by itself. Gate: the suite gives the same result with and without real fonts.
2. **Tighten the measure.** Report how many letters are within half a dot, beside the count of same cases.
3. **Add whole-number layout units to line breaking,** behind `ParaLayout`, converting at its edges. Run old and new side by side on the saved cases and list each difference.
4. **Give the renderers finished letter positions,** rounded in one place. Remove `printed_transform`, `expanded_text` and the 0.75 pt slack.
5. **Move page and table positions to the same unit.** One function answers "does it fit?".
6. **Retry the corrections in section 5** and delete those that are no longer needed.

After that, joining the body and cell paths (section 4) can be done one feature at a time. It doesn't have to be decided now.

## What would change this

- **Word's fitting unit is not a fixed one.** If it depends on the font size, printer or `VDMX`/`hdmx` tables, step 3 needs that information from the font identity. The plan still holds.
- **Word's rounding turns out to be one simple last step** from positions Quire already has. Then steps 1, 2 and 4 are enough, which is nearer to option A.
- **Word positions lines from rounded heights that feed back into page breaks.** Then steps 3 and 5 have to land together.
- **Exact positions can't be explained even for plain paragraphs.** Then don't start step 3; do steps 1 and 2 only.

## Not determined

- Word's actual units and order of rounding. That is the text research's question.
- Which font Word uses for 测 in MS Mincho. 14.3 pt fits both MS Mincho and SimSun.
- Whether `VDMX` explains every height that differs. It fits Agency FB, but Aptos Serif and Book Antiqua weren't traced.
- How many of the 383 rules are corrections in disguise. Only retrying them on a new core can show that.

## Appendix: rounding steps and tolerances

### Units along the way

| Stage | Unit | Where |
|---|---|---|
| DOCX and DOC | Twips, half-points, EMUs (whole numbers) | `quire-model` |
| Into layout | `f32` points | `quire-model/src/units.rs` |
| Shaping | `f32` points per letter, from the font's design units | `shape.rs` |
| Lines, pages, tables | `f32` points, added up | `para.rs`, `flow.rs`, `table.rs` |
| Cache keys | Raw bits of `f32` | `lib.rs:1174` |
| PDF | Unrounded points; sizes as written (11, not 11.04) | `quire-pdf/src/lib.rs` |
| Screen | Points × zoom | `quire-rune/src/lib.rs` |

### Rounding

| What | To | Where |
|---|---|---|
| Exact line heights | 1/4096 pt | `para.rs:1968` |
| Other line heights | Not rounded | `para.rs:1955` |
| Letter spacing | 1/4096 pt | `shape.rs:758` |
| Scaled letter widths | 1/2048 em | `shape.rs:609` |
| Raised and lowered text | Half-points, then 600 dpi | `shape.rs:518–580` |
| Small capitals | Half-points | `shape.rs:844` |
| Tab leaders | 0.12 pt (600 dpi) | `para.rs:334` |
| Empty line clip | 1/4096 pt, then 600 dpi | `lib.rs:127` |
| Fixed table columns | Whole twips | `table.rs:935–970` |
| Column shares | 1/5000 of the table | `table.rs:950` |
| Rotated cell text | Up to a twip, plus 0.3 pt | `table.rs:2391` |
| Room for shape outlines | Up to 0.75 pt | `flow.rs:1152`, `shape.rs:3347` |
| Missing pictures, art borders | 600 dpi | `flow.rs:1880`, `art_border.rs:148` |
| Explicitly scaled text (PDF, three families) | 600 dpi | `quire-pdf/src/lib.rs:23` |
| Expanded text (PDF) | −1/1000 em per letter | `quire-pdf/src/lib.rs:37` |
| Vector picture boxes (PDF) | 0.01 pt | `quire-pdf/src/lib.rs:1263` |

### Tolerances

| Question | Tolerance (pt) | Where |
|---|---|---|
| Does a word fit the line? | 0.0000977 | `para.rs:447` |
| Other line checks | 0.01 | `para.rs:444` |
| Does a line fit the page? (placing) | 0.001, or 0.000122 for exact lines | `flow.rs:6036` |
| Does it fit? (keeping together) | 0.01, or 0.000122 for exact lines | `flow.rs:5518` |
| Other page checks | 0.01 | `flow.rs:14` |
| Lines on the document grid | 0.001 of a grid line | `para.rs:1977` |
| Table column widths | 0.0001–0.01 | `table.rs:2194–2571` |
| Row edges | 0.01 | `table.rs:197–283` |
| Space beside a floating table | 0.1 | `flow.rs:7281`, `:7304` |
| Objects outside the margins | 0.1 | `flow.rs:1735` |
| Wrap outlines | 0.01–0.5 | `flow.rs:1553`, `:1784–1860` |
| New fragment when a letter has moved | 0.75 (0.01 in distributed lines) | `para.rs:2264` |
| Stretched letters | 0.01 | `para.rs:2323` |

### The 11 tests that fail with real fonts

| Test | Cause | Verdict |
|---|---|---|
| `arial_narrow` | The narrow files belong to family "Arial" with a narrow width class. The family is found, but the width is never asked for, so regular Arial is drawn (n = 1139, not 934). `named_weight` (`fonts.rs:387`) handles only weights | Quire error |
| `office_fonts` (Agency FB) | The width is right (77.3). The *height* is 112.3, not 118.5: Quire uses the font's `OS/2` height (2299 units) and never reads its `VDMX` table, which gives about 2425. Word measured 2427 | Quire error |
| `word_font_kerning` (Garamond) | There is no bold italic file. Word slants the bold; Quire emboldens the italic, whose widths differ | Quire error |
| `arabic_kerning` | Arabic fonts always kern in Word. That rule needs the name, so kerning is off: −446. With it on, the font itself gives −646 (Word −648) | Quire error |
| `font_stand_ins` (Symbol ∃) | Readers store symbols as Unicode, but the real Symbol font only has private codes. Nothing maps them back, so another font draws them | Quire error |
| `symbol_glyph_ink` (2 tests) | The same, so the letters come from another font. But expecting letters to be *stretched* only makes sense for a stand-in | Both |
| `emoji_size` (Wingdings 2) | The symbol-font exception needs the name, so the letter becomes an emoji | Quire error |
| `symbol_letters` (MS Gothic) | "Has its own symbols" needs the name, so MS Gothic's own box gets Segoe UI Symbol's width | Quire error |
| `korean_text` (SimSun) | SimSun has no Korean letters. "Always one em wide" needs the name, so a fallback font's width is used | Quire error |
| `layout` (MS Mincho) | The font lacks 测, so Noto Sans CJK's own line height is used (20.7 pt, not 14.3) | Quire error |

### Font tables against real fonts

The tables were checked against 100 installed faces in 34 families. Latin widths nearly always match. The exceptions:

- Noto Sans, Noto Serif and IBM Plex Serif differ widely, because Word has other versions. Noto Sans and IBM Plex Serif use their tables even when installed, on purpose.
- Heights differ for 14 faces in 5 families.
- `FACE_HEIGHTS` lists measured bold and italic heights for 38 fonts that often differ by about 7 units. That looks like rounding at one size recorded as if it were part of the font.

### Corrections · 29 December 2026

Fonts now have an identity apart from the face that draws them, and the 11 tests pass in every setup. Checking the explanations above in Word changed some:

- **Agency FB's** height isn't from `VDMX`. Word uses the bounding box in `head` for the regular and bold faces (2015/410 and 2042/410), and `OS/2` for those it slants. Why is unknown.
- **`FACE_HEIGHTS` was rounding**, as suspected. At 40 pt the lines of Book Antiqua, Century, Traditional Arabic and Arial Narrow are as high as their files say in all four styles. The entries left are for fonts without files.
- **East Asian fonts** get `round(0.15 × height)` more above and below, in whole units of the font.
- **Calibri takes over** the Greek letters Agency FB lacks.
- **An installed font can be another version than Word's.** So the data always wins, even when a font of that name is installed. Without data the installed font decides, since nothing better is known.

### How things were counted

- **Saved cases:** Quire's PDF against Word's stored one, using the corpus comparison. "Lost" means a case that matched before and no longer does.
- **Rules:** comments naming Word in `flow.rs`, `table.rs`, `para.rs` and `shape.rs`, with neighbours within two lines joined, then a random 60 read and sorted by hand. The sorting is a judgement.
- **Fonts:** real fonts from the test machine against a setup hiding them. The two East Asian failures need the East Asian fonts as well.
- **Not all runs are independent:** existing exceptions are tuned to the present rounding, so losses in the experiments are partly theirs. They show what a change touches, not that Word doesn't round that way.
