# Quire project plan

This is the durable record of Dominic’s decisions. Add a dated entry when he changes direction. Keep the active queue in [TODO.md](TODO.md) and supporting material in [references.md](references.md).

## Product decisions · 25 December 2026

1. **100% Word compatibility is the target.** A document should look the same in Quire, in its PDF and in Microsoft Word. Editing one sentence must preserve the rest of the file, including features Quire cannot edit yet.
2. **Google Docs is the reference for features and UI.** Match the familiar placement, behavior and shortcuts of its controls. Keep files local and the writing surface uncluttered. Compare real editing tasks and screenshots at several window widths.
3. **Opening a document should feel as fast as opening text in Neovim.** Aim for 1–4 ms per edit on large documents. Reuse the font system and layout engine, shape only changed paragraphs, lay out visible pages first and defer image decoding. Measure cold startup, first useful frame, full pagination and typing latency separately.
4. **Recover Word’s layout rules systematically.** Use controlled experiments to find the undocumented behavior. Reserve unseen real documents for measuring whether the rules generalize.
5. **Distribution:** Linux x86-64 nightlies; versioned releases also include Apple Silicon macOS builds. Choose the icon after reviewing the concepts.

## What counts as compatible?

Start with a reproducible reference environment. Record the Word build, Windows build, compatibility mode, locale, installed and downloaded font versions, printer settings and export options. Keep the original references when any of these change. Repeat a control set before comparing results across environments.

Measure two independent outcomes:

- **Layout and drawing:** compare page count and size, line and page breaks, glyph origins, baselines, object bounds, borders, colors and finally rendered pixels. A matching page count can hide an incorrect line break. A matching text layer can hide a missing image.
- **File integrity:** open, save and reopen; require 0.000% visual difference for an untouched document, valid package relationships and XML order, and no repair dialog in Word. Compare untouched parts byte for byte. Repeat with a small edit and check that only intended content changes. Include unknown markup, tracked changes, styles, fields, numbering, drawings and embedded objects.

Track results by format, mode and subsystem. A test suite can establish exact agreement on the inputs it covers. It cannot prove agreement on every document or every Word version.

## Use Word as a measuring instrument

| Source | Use |
| --- | --- |
| Word’s PDF export | Reference for printed layout. Extract glyphs, font names, outlines, line segments and object geometry; rasterize for final visual checks. |
| Word automation (COM) | Query range positions, pages, lines and resolved formatting. Compare with the PDF before trusting a new measurement. |
| Files saved by Word | Observe defaults, normalization, relationships and compatibility settings. Save as binary DOC, close and reopen in Word before printing a legacy reference. |
| Font files and public standards | Derive candidate rules from actual advances, kerning pairs, OS/2 tables, hinting, script support and documented defaults. |

Use small, deterministic cases with ordinary document defaults. Give each case an independent label and an end marker. Keep an undisturbed control. Avoid cross-case state from list numbering, fields, sections, footnotes and cached font substitutions. Use separate files when necessary. Reject missing labels, failed exports and ambiguous extraction. Inspect representative successes and failures side by side.

## Work from measurements to pages

An incorrect advance can move a line, change a table’s height and push a footnote onto another page. Find the first divergence before changing downstream layout.

| Order | Area | Questions to answer |
| --- | --- | --- |
| 1 | Font resolution | Which face supplies each glyph? When is a face synthesized, downloaded or substituted? |
| 2 | Character metrics | In what order are kerning, scaling, tracking, hinting and rounding applied? |
| 3 | Lines | At what width does each run wrap? How do spaces, tabs, hyphenation, punctuation and justification change that threshold? |
| 4 | Vertical metrics | What sets the baseline, leading, line box, script size and shift? |
| 5 | Paragraphs | How do indents, spacing, borders and neighboring styles combine? |
| 6 | Lists | How do labels, hanging indents, restarts and tab stops interact? |
| 7 | Tables | How do grid widths, percentages, autofit, margins, spans and minimum heights compete? |
| 8 | Pagination | Which lines or rows must fit together? Where do keeps, widow rules and explicit breaks take precedence? |
| 9 | Floating objects | How do anchors, wrap distances, collisions, text boxes and indents determine available space? |
| 10 | Page composition | How do sections, balanced columns, notes, headers, footers and fields alter the page body? |
| 11 | Specialized layout | Recover equations, RTL, East Asian and vertical typography, charts, shapes and WordArt. |
| 12 | Legacy behavior | Repeat relevant experiments in older compatibility modes and binary DOC. Separate import errors from layout differences. |

## Recover a rule

1. **Pose a numerical question.** Define input units, output, a plausible formula, counterexamples and an independent validation set before fitting.
2. **Sweep one property.** Hold everything else still. Test zero, defaults, extrema, negative values where valid and values immediately around suspected transitions.
3. **Find the boundary.** For a monotonic predicate such as “does this line fit?”, verify both endpoints, batch midpoint probes and bisect until the bounds differ by one twip. Verify both neighbors. Scan nonmonotonic intervals directly. Vary glyph sums to probe fractions of a twip.
4. **Search for the formula.** Compare integer and fixed-point arithmetic, rounding before versus after summation, rounding direction, font metrics, device resolution and clamping. Fit on one set; look for changes in the residuals by font, size and mode. Choose new experiments where competing formulas predict different outcomes.
5. **Test interactions.** Cover pairs of relevant properties. Add higher-order combinations where the evidence warrants them. Check invariants such as splitting an identically styled run. Verify the invariant in Word first. Fuzz the remaining combinations and minimize failures while preserving the original discrepancy.
6. **Implement and challenge.** Add a focused Rust test with Word’s numbers. Validate adjacent values, unseen inputs, previous sweeps, file integrity, screen/PDF consistency and performance. Investigate every newly failing case. Keep the simplest general rule supported by the evidence.

**Example:** On 144 measured wrap thresholds, Quire let 33 lines fit one twip early. A separate 480-case experiment varied overflow in units of 1/1024 twip. Word accepted every probe at 0, 1 or 2 units and rejected every probe from 3 through 19. Tightening only the text-fit comparison recovered all 144 thresholds. The experiment bounds the tolerance for those inputs; other scripts and layout paths still need independent checks.

## Make the experiments reusable

Keep a versioned local database of experiment definitions, inputs, raw observations, reference fingerprints, inferred rules, counterexamples, validation results and implementing commits. Preserve the generator, seed and exact files. Record whether evidence is measured, inferred or still approximate. Cache Word output by content **and environment**. Reuse it across Quire revisions.

Automate the repeatable work: generate → render → extract → compare → cluster by first divergence → minimize → propose discriminating probes → verify. Give each agent one research question and a stopping criterion. The agent reviews the evidence, implements the rule and records exceptions. Routine generation and comparison should run without a model.

## Keep the final exam independent

Freeze a fresh sample before fixes, score the same files afterward and report the denominator, exclusions, pass count, mean error, page counts and paired gains and losses. Keep hidden files away from fixers. When a blind failure motivates a new study, describe the feature, make a synthetic reproduction and retire any exposed example from future blind evaluation.

The current 3% ink-error cutoff is a coarse corpus signal. The sweep’s 0.75 pt horizontal and 0.4 pt vertical tolerances are diagnostic. Tighten them as measurement noise is understood. Preserve exact boundary tests and pixel comparisons alongside the headline numbers. If targeted tests improve while fresh results stay flat, revisit which interactions and drawing features we measure.
