# Current work

Phases are defined in [PLAN.md](PLAN.md). Phases 1 and 2 are done; their checklists are in Git at `1a979ad7`. **Phase 3 is under way.**

## Start here

As of 1 January 2027 (v0.9.0), 998 of 2,235 real documents match Word's PDF exactly.

1. Read [what is measured and what is built](docs/research/README.md). It also says how to tell old rules from measured ones.
2. The test files, lab notes and builder handoffs are in `../quire-corpus`, which is not in Git and exists only on Dominic's main machine. Don't delete it.
3. `../quire-corpus/sweep/BUILD.md` is the brief for a builder. Each area's `../quire-corpus/sweep/build-*/HANDOFF.md` says what was built last and what comes next. For table lines read `RESUME.md` there too: a step on paragraph borders is unfinished.
4. Run `../quire-corpus/sweep/check.sh BRANCH` before merging a branch. It must report `worse 0`. Read the code too. Afterwards move `swarm/main` to `main`, push both and run `python3 tools/gate.py baseline`.
5. Word runs in a Windows VM: see [the reference environment](docs/reference-environment.md). Its updates stay off.

## Where the notes are

- Line and page breaks: `../quire-corpus/sweep/sw-flow/causes.tsv` sorts every document that breaks elsewhere than in Word (89 left), and `HANDOFF.md` there says what to take next.
- GitHub issues 75 (notes in columns in mode 15, second round), 51 (joins of table lines; pull request 74 waits for changes: tables that go on over a page), 76 (rows split across pages, fourth round) and 73 (edges of the fills in shaded cells) are for Muse, an outside builder that works in `../quire-swarm/muse-*` by `../quire-corpus/sweep/MUSE.md` and opens pull requests. So are nine whole areas put up on 1 January 2027, each with a goal and a lab of random documents, to be worked in stages with several pull requests: 61 (letters, except right-to-left and justified East Asian), 62 (text boxes and groups), 63 (floating tables), 64 (documents where only pixels differ), 65 (charts), 66 (formulas), 67 (shadows and gradients), 68 (tight wrapping, and square wrapping in old modes), 69 (turned text). Issue 77 asks Muse why its mistakes slipped through. Since 1 January 2027 it must run `muse.sh ready TOPIC` (the whole review) before a pull request; run the same on your merge branch. Don't give those topics to other builders. Thirty-one pull requests were merged by 1 January 2027, after a full check, reading the code and new prints in Word. It does well, but sometimes guards a rule so that only the lines it fits are touched, and doesn't always look at the page. For anything that changes colours or pictures, also run `../quire-corpus/sweep/colours.py OLD NEW TMP`, which `check.sh` leaves out. The tools for reviews are in `pr-review/` beside it.
- Right-to-left text and justified or squeezed East Asian lines: an Opus builder since 1 January 2027, 2 PM, in `../quire-swarm/build-rtl` (branch `rtl-letters`), notes in `../quire-corpus/sweep/build-rtl/`.
- What the builders stopped on 31 December left for later: `../quire-corpus/sweep/build-letters/STOPPED.md`. `sw-damaged` never got anywhere.

## Next, by number of documents

Documents where only this is wrong, so fixing it makes them exact:

- [ ] **Letters** (122): the space between letters. Then line starts (25, and 33 with both).
- [ ] **Table lines** (81): paragraph borders, cell shading, joins, theme colours.
- [ ] **Pixels only** (94): same layout, different pixels. Not sorted by cause yet.
- [ ] **Pictures** (about 60, for content or position): cropped and small pictures that Word shrinks, wrapping, text boxes. Rules are in [word-images.md](docs/research/word-images.md).
- [ ] **Line heights and spacing** (16, and more together with others).

Then the measured rules that aren't built: the document grid, vertical alignment, how notes split, and rows split across pages (after cells that span columns).

## Keep for later

- `testPageref`, `fdo69649`, `style-inheritance` (3,374 → 4,025 pt) and `tdf118361_RTLfootnoteSeparator` count as worse since 31 December 2026, when fields and leaders began to be written in text order: the comparison pairs them differently, no letter moved.
- Got worse at the end of 31 December 2026, none exact before: `web/0cffafc4bf08`, `2461adfcf9b9` and `30b4a39caa7d` (Arabic letters have no places yet), `25e5dc979925`, `b87bc47ac054` and `f53cb4246b61` (squeezed lines of East Asian text with other letters), and `53524a1fa8f1` (widths of quotes and some signs).
- Saving a `.doc` as `.docx` drops what doesn't show, such as the text's language. 21 `.doc` files also print slightly differently afterwards, because Word starts new PDF strings where that changes and where its file has a new page of text, and the `.docx` has neither.
- `docfuzz.py` and `emffuzz.py` in `../quire-corpus/sweep/damaged/` make damaged files and export them: no crash or hang in 6,000 since 1 January 2027.
- White shading read from `.doc` files since 1 January 2027 gives a few documents one or two fills Word doesn't draw, such as `web/12f8c775bf6a.doc` and `web/ace4ab267dd8.doc`. `web/5b456f86d1d8.doc` has 283, but also 409 fewer missing. Cause not looked at.
- Small leftovers of 1 January 2027: `tdf149089` (a footer's top border a dot too low), a border each in `tdf77417`, `tdf158349_SDTstreamStateStack`, `web/cdffa1c39728` and `web/dab6937169ab`, one Chinese line with a tab in `web/21f6593ff166.doc`, text beside a picture in `web/d4dd702be15b.doc` (page 12), `tdf123873` and the background of `chart-in-footer`. Shading above lines of "at least" height starts a dot too high if there are several. Cambria's box for a missing letter has a question mark in Word. A figure dash (U+2012) should allow a line break in modes 14 and 15.
- Junction squares where table lines meet: of 1,989 added on 1 January 2027, 1,487 are exactly where Word has one. 90 in `web/8bda297131c9.docx` have another colour in Word; most of the others weren't looked at.
- `lo/ooxmlexport__tdf49073.docx` counts as worse since 31 December 2026 (51 → 141 pt) though its letters are nearer: Word writes furigana within the line, Quire after it, and the comparison goes by that order.
- Eight East Asian `.doc` files print up to 0.1 pt differently once saved as `.docx`, because saving joins runs that look the same and the PDF starts a new string at each run.
- Got worse on the evening of 31 December 2026, none of them exact before: `web/75f7dba55aff.docx` (581 → 636 pt, its empty first line seems 0.3 pt too short, which old rounding partly hid), and by about 20 pt `24f1e0bb1e58`, `49cdde51285d`, `28b7b745a263` and `74bc0f73e457` (in the one looked at, a table column starts a dot too far left).
- Never right, but not noticed until `tools/exact.py` compared whole pictures (31 December 2026): `msobrightnesscontrast.doc` (0.1% of the pixels off by 1), `n325936.doc` (Word shrinks its picture to 103 × 73 pixels) and `tdf131776_StrikeoutGroupShapeText.docx` (the empty picture behind a grouped text box is 215 pixels wide in Word, 216 in Quire; nobody can see it).
- Got worse on 31 December 2026, none of them exact before: `lo/ooxmlexport__picture-wrap-polygon.docx` (41 → 55 pt, its tight wrapping edges were already wrong), `web/b1ed4a6b0228.docx` (17 → 24 pt, three centred lines beside an old-format shape a dot too far left) and `web/390fb5b8d631.docx` (102 → 136 pt, right-aligned text in a header's table, whose cell edge isn't measured).
- Lost when shapes, frames and positioned tables moved to whole twips (31 December 2026): `tdf133070_testRelativeAnchorHeightFromBottomMarginNoFooter` (one pixel row). `tdf133701` and `tdf80635_pageLeft.doc` got worse. Reasons are in `../quire-corpus/sweep/build-objects/HANDOFF.md`.
- `lo/ooxmlexport__fdo82123.docx` was exact until in-line pictures were cut at their line's printed box (31 December 2026): Quire cuts its picture 0.04 pt too high, and Word doesn't cut it. Three more documents aren't cut in Word either. The cause is unknown.
- Saving a DOCX still takes links and references apart that go on past a paragraph. `docx/stretch.rs` stops counting there.
- The result of a field Quire works out (`PAGE`, `SEQ`, `PAGEREF`, plain `REF`) is still one object, so nothing can be typed inside it, and formatting applies to all of it.
- Rare losses once a header or footer is edited (the body has them on every save): `w:displacedByCustomXml`, bookmarks that end between a table and a paragraph, `w:cr` (saved as `w:br`), the row and cell properties of a few tables and fractions in line spacing. A tracked change on a tracked paragraph mark (`tdf123460`) changes on every save.
- Colours the user picks are always plain RGB: there are no theme colours to pick from. A themed colour is saved with the value its file had, also where that isn't the one its tint or shade gives.
- Pasting into another document: section breaks don't come along (Word brings them with their headers). A built-in style the document doesn't list comes with the source's look, where Word uses its own. A theme colour's saved value stays the source's until Word opens the file. Word also adds 10 pt after pasted list items.
- Once a document is edited: moved text (`w:moveFrom`, `w:moveTo`) is saved as deleted and inserted, `thaiDistribute` alignment as left, and the paper code of `w:pgSz` is lost. A tracked change inside a field's code stays when all changes are accepted or rejected.
- Dash-dot and other rare underlines, about 170 decorative borders and rare page number formats are kept, but drawn as the nearest kind Quire has. Binary DOC still turns them into that kind.
- A date control bound to a document property and set in another language shows its stored date, as Quire can't write the names of months and days in it.
- Text one person inserted and another deleted keeps only one of the two changes. A bookmark over table columns loses its `w:colFirst` and `w:colLast`.
- MuPDF sometimes hints a TrueType glyph differently in two PDFs with the same outlines, places and lines, so `tools/exact.py` finds pixels in 25 of 630 underline cases. Poppler draws 23 of them alike. Compare with a second renderer before calling such a page wrong.
- Leads from the 11 failures: autofit tables with a negative indent, table indents in binary DOC, page backgrounds and art borders in DOC, nested VML groups. See [docs/features.md](docs/features.md) and `quire-corpus/census/failures/`.
- One document of the retired set gets worse with the real Calibri and Cambria (error 0.0 → 5.8). It hasn't been opened.
- Earlier experiments are in `quire-corpus/sweep/Q*26/` and `quire-corpus/swarm/found.md`. Reuse their Word measurements where the environment is known.
- Held-back rules to revisit: 600 dpi font sizes (`QV26`) and multi-row merged cells (`QAC26/full.patch`).
- Report a bug to Rune (Dominic agreed on 31 December 2026, then put it off; no details of Quire in it). A see-through `Shape::fill` has darker pixels along an edge where three points of the outline are almost in line, seen with Rune bbbf8f0d. The cause may be that a triangle with almost no height still paints a soft edge, sometimes on the wrong side. First check that it's still there: drawn alone with Rune 45c8ed15 and its off-screen capture, the outlines that showed it had at most one dark pixel in 90 tries. bbbf8f0d wasn't tried that way, so either newer Rune is better, or the bug needs the graphics card or the exact place on the page. Those outlines and the start of a test are in `quire-corpus/rune-bug/`. Related: Rune's closed issues 10581 and 10340. Quire works around it in `drawing_els` (`through`).
- Menu shortcuts almost touch the menu's right edge since the Rune update of 29 December 2026. The spacing is inside Rune's menu.
- Unfinished edits remain in the `QBH26` and `QBI26` worktrees.
- Dominic still needs to choose an app icon. The macOS build is only smoke-tested by the release workflow; nobody has used it on a Mac.
- Offered to Dominic, no answer yet: a PDF export that keeps JPEGs at full quality. Quire re-encodes them as Word does.
