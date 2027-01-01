# Quire project plan

Dominic's decisions and the order of work. Current tasks are in [TODO.md](TODO.md), tools and sources in [REFERENCES.md](REFERENCES.md). The previous plan and queue are in Git at `d3f8931`.

## Product decisions

1. **Dominic can trust Quire like Word.** Documents look the same in both, and editing one sentence preserves the rest of the file, including features Quire can't edit yet.
2. **The target is pixel-perfect**, under the test conditions below.
3. **Google Docs is the reference for features and UI.** Files stay local and the writing surface uncluttered.
4. **Opening a document feels as fast as opening text in Neovim.** Aim for 1–4 ms per edit on large documents.
5. **Measure Word, then write the code.** Don't guess rules or tune to individual documents.
6. **Common features first.** Rare ones matter too, but come later.
7. **Build a solid foundation before adding layout rules.** Take the time to research, observe Word, build good tools and settle the architecture, even if that means going back a few steps.
8. **Old tweaks may break.** When a measured rule replaces a workaround, remove the workaround, even if some documents look worse for a while. Note what got worse and why. Numbers measured in Word still count.
9. **Quire comes first, the spec later.** Derive the spec from the finished code and its measurements.
10. **Stay current on Rune.** It moves fast and Quire has no users yet, so update the pinned revision often. Check that layout and PDF output don't change.
11. **Few tests.** The 414 layout test files from before the Word measurements were deleted on 29 December 2026: they mostly repeated tweaks that phase 3 replaces. The merge gate guards layout with real documents. Tests for reading and saving files stay. New layout tests are only for rules measured in Word. The old files hold some of Word's numbers; see them with `git show 1a3da2b:crates/quire-layout/tests/`.
12. **Distribution:** Linux x86-64 nightlies; versioned releases also include Apple Silicon macOS builds.
13. **A field's saved result is ordinary text between two marks.** Quire shows it like the text around it, so formatting, links, bookmarks, pictures, tracked changes and nested fields in it need no special care, and tables of contents already worked this way. The marks hold the field's code as read. Only fields whose result Quire works out itself (page numbers, captions, plain references) or that show nothing stay objects. Those are saved as they were, with only the changed formatting replaced, until their result changes.
14. **Pasting into another document does what Word does by default.** A style of the same name stays the document's, a missing one comes with its whole look, theme colours and fonts follow the document's theme, and lists, notes and bookmarks come along. The clipboard carries a small DOCX of the copied content for this, in a format of Quire's own (`docx/clip.rs`).
15. **A part of a file that wasn't edited is written back as it was**, and edits keep the source's run cuts, because Word places text a little differently depending on them.
16. **Tests compare using exactly the font files Word had** (`quire-corpus/fonts/reference.conf`). Outside tests, Quire uses the fonts people have installed.
17. **PDF pictures are encoded as Word does it**, including its JPEG recompression, so that pixels match.
18. **Old workarounds go as measured rules replace them**, not in one big cleanup (31 December 2026). Whoever adds a measured rule also removes the unmeasured workarounds it covers.

## Why we restarted · 28 December 2026

- After the switch to synthetic measurements, matching cases rose from 4,571 to 10,016 of 10,617, but unseen real documents stayed at 108 of 119. We measured what failed in random tests, not what people use.
- The main score renders at 60 dpi, accepts words within 2 pt in any font and passes documents with up to 3% error. On the 27 basic fixtures, 94.5% of characters are within 0.25 pt of Word, but only 4% are within 0.02 pt.
- Word's PDFs use font sizes in whole 600 dpi dots (11 pt becomes 11.04). Quire writes 11. The fix matched all 768 sizes tested but was held back because one document went from 2.98% to 3.03% error.
- Rules are scattered across code, tests and task notes. No list shows what is known or missing.

## What pixel-perfect means

Word itself can lay out a document differently with other fonts, versions or printers. Every result therefore names its reference environment: Word and Windows builds, exact font files, printer, compatibility mode, locale and export settings.

| Level | Requirement |
| --- | --- |
| **Layout** | Same fonts, line breaks and pages. Every glyph, line and object at Word's position, after Word's own rounding. |
| **PDF** | Zero differing pixels when one pinned renderer draws Word's PDF and Quire's at the same resolution. |
| **Screen** | Same layout as the PDF. Text smoothing varies by system and display, so it is checked separately and not expected to match Word's pixels. |
| **File** | Untouched parts survive saving, and Word opens the result without repairs. |

Without the document's fonts, substitutes can match layout but not pixels. Report those results separately.

## The work

### 1. Find what to measure

Count what real documents use before studying how Word draws it.

- Count features, values, fonts (including theme fonts), sizes, languages, compatibility modes and formats, and which features occur together.
- Our web sample leans toward published files. Add other sources, such as Word's own templates and default new documents, and report each separately.
- Rank by the share of documents affected. Define the common set as the features needed to fully cover 90% of sampled documents.
- Diagnose the 11 failures in the current unseen set, then retire it and collect a new one.

**Done when** a ranked feature list exists, with every common feature marked measured, partly measured or unknown.

**Result, 28 December 2026:** [docs/features.md](docs/features.md). The common set is 156 features: 36 measured, 116 partly measured, 4 unknown. None is confirmed exact.

### 2. Go back and lay the foundation

Pause new layout rules and get the parts everything else depends on right. This phase is for research, tooling and design, not for raising the match count.

- **Observe:** learn how Word positions plain text: its units, where it rounds and in what order. Start with font sizes and glyph positions.
- **Reference environment:** pin it and show that repeated Word exports agree.
- **Fonts:** use the real fonts locally, so font differences can't hide layout errors.
- **Measuring tools:** compare glyph positions, lines, pages, object bounds and pixels exactly, and report the first difference. Check the tools by comparing Word with itself and with deliberate small errors.
- **Architecture:** compare Word's behavior with Quire's floating-point points, scattered rounding and font override tables. Decide what to keep, change or replace, and record why. Rebuilding a part is fine when the evidence supports it.
- **Existing rules:** recheck those that depend on anything changed here. Some may only compensate for errors underneath.
- **Merge rules:** a measured rule isn't rejected because the old score moves slightly. Explain every regression, since it may expose another error that used to cancel out.

**Done when** the architecture decision is recorded and implemented, and one plain page each in Arial, Times New Roman, Calibri and Aptos has zero differing PDF pixels. Phase 3 doesn't start before then.

**Decided by Dominic, 29 December 2026:**

- **Architecture:** keep Quire and rebuild how it measures and places text, in this order. The [Word measurements](docs/research/word-text.md) allow a smaller change than the [review](docs/research/architecture-audit.md) proposed.
  1. **Fonts:** layout is the same whether the real font or a substitute is installed. It asks what Word's font is, never which font draws it.
  2. **Precision:** line measurements as fine as Word's, without rounding to printer dots.
  3. **Placement:** a separate last step puts whole lines on Word's 600 dpi grid. The PDF and the screen share it, and it never feeds back into line breaks. The PDF has it, and the four plain pages are exact at 150 and 600 dpi; the screen draws the same letters at the same places.
  4. **Pages and tables:** move to the same units, then retest old rules that may have hidden these errors.

  If plain pages still aren't exact after step 3, stop and reconsider the larger replacement.
- **Merge rule:** adopt the [gate proposal](docs/gate-proposal.md), with one change. A rule may leave small errors on its own cases if each cause is identified and written down.
- **Reference:** updates stay off on the Windows test machine. Update on purpose, about monthly, and recheck the references before accepting the new version.

### 3. Measure and implement

Work through the [common set](docs/features.md) from the bottom up: characters, lines, paragraphs, lists, tables, images, headers and footers, pages. For each feature:

1. Decide which questions need answers and design experiments for them.
2. Measure Word. Vary one property, then the combinations that occur in real documents.
3. Implement the general rule, with a test that uses Word's numbers. Note the evidence and any unknowns beside it.
4. Test on unseen cases. If one fails, go back to measuring rather than patching that case.

**Done when** every feature in the common set is exact on unseen cases. Then score fresh real documents, which decides whether the approach works.

**When an area is finished** (decided with Dominic, 1 January 2027): "better" isn't "done". Improvements may still go in step by step, but an area stays open until Quire passes its whole exam, and finished areas are reported before the number of exact documents. An exam has:

1. **The full list:** every setting of the area with every value, every pair of settings, the compatibility modes, and extremes, such as a row taller than a page. Written down before more is fixed.
2. **Surprises:** random mixes the builder has never seen, made by someone else, with new seeds each time. They show what the list forgot.

It passes with **zero** differences from Word and no visible word missing, in many small documents, so that one error doesn't push everything after it out of place. Speed, typing in the app and saving are tested too, and the old guesses are gone from the code. A passed exam runs before every later merge. A real document that still fails adds its case to the exam.

Nothing merged so far is tested again just for this, unless its area comes up. Builders run the whole review themselves before they open a pull request.

**Mismatch finder** (tried and dropped by Dominic, 30 December 2026): random documents compared with Word and shrunk without AI. It found 5 of 14 known errors again, and 61% of its differences were known already. Common errors hid the rare ones. Its 14 best new finds are test cases for phase 3, in `quire-corpus/leads/finder/`. The tool and its scorecard stay on the unmerged branch `mismatch-finder`.

**Progress, 1 January 2027:** 998 of 2,235 real documents are exact. What is measured and what is built is listed in [docs/research/README.md](docs/research/README.md).

### 4. Widen

Repeat the cycle for less common features: Cyrillic and other scripts, binary DOC, older compatibility modes, equations, charts and the rest of the ranked list.

### 5. Derive the spec

Once Quire works, turn its code, tests and measurements into a detailed spec of Word's layout, so that someone else could build a compatible engine much faster than we did. Until then, the only spec work is keeping each rule's evidence with its code and test.

## Approved, not started

**Offer to install missing fonts** (approved by Dominic, 31 December 2026, for later).

- When a document uses fonts that aren't installed, a slim bar above the page names them: **Install**, **Details**, ✕. Not a pop-up. ✕ hides it for those fonts for good.
- Details lists each missing font, what Quire shows instead and whether it can be installed.
- Quire goes online only after a click, and downloads straight from the font's publisher. It never ships or hosts the files.
- Fonts go into the user's own font folder, without a password, and the page redraws at once.
- Sources: Aptos from [Microsoft's download page](https://www.microsoft.com/en-us/download/details.aspx?id=106087), open fonts from Google Fonts. Arial, Times New Roman, Verdana and Georgia perhaps from Microsoft's old free font packs: check the licence first. Calibri and Cambria only come with Microsoft products, so for them offer **Choose font files…** and keep the substitutes.
