# Quire project plan

**Goal:** Quire shows and prints every document exactly like Word, feels like Google Docs, and is as fast as Neovim.

We get there in three steps. What we're working on now is in [TODO.md](TODO.md).

## Step 1: Define

List every area of Word that affects how a page looks, with all its settings and values: [plans/step-1.md](plans/step-1.md).

**No measuring or coding until Dominic agrees the list is complete.**

## Step 2: Measure, one area at a time

**One issue is one whole area, with its questions as a checklist.** One agent works on it for a few hours and ticks off every question before the test. The test covers the whole area with its settings mixed, and results are recorded per question, so a failure shows what was missed. The test compares only what the area itself decides, so that a mistake in one area doesn't fail another.

- **a) Make example documents.** A thorough, comprehensive set for the area: every setting and value, the combinations that matter, and weird edge cases. How good this set is decides how good the rules are.
- **b) Print them in Word.** This is the bottleneck, so send everything at once.
- **c) Measure the results.**
- **d) Write the rules** in `docs/spec/AREA.md`.
- **e) Test the rules** on documents *made by a different agent* and printed in Word. The author hasn't seen them.
  - **The rules get everything right:** the area passes. The agent reports back and opens a pull request.
  - **Anything is wrong:** it's a **FAILURE**. Record it in [plans/results.md](plans/results.md) before doing anything else.
- **f) After a failure, go back to a)** and make better example documents, then go through the other steps again with new test documents. Don't just patch the rule until the failed documents fit.

**Recording failures is the most important part.** The rules should pass the first time in most areas. We try a handful of areas first. If most of them fail, the process is flawed: stop and change it (better prompts, stronger agents, another approach) before doing more areas. The plan only works if step 2 works.

## Step 3: Code, one area at a time

Turn the area's spec into code and delete the old code it replaces. If the spec doesn't answer something, go back to step 2. Never guess.

**Done when** Quire matches Word with zero differences on all the area's documents and on new ones, it's no slower, editing and saving work, and Dominic agrees. These documents are then checked before every merge.

## Rules

- Steps 2 and 3 run as a pair for each area. A few areas can run at once, but none is left half done.
- Earlier measurements and code are a head start, not proof. Every area goes through both steps.
- Work that several areas depend on comes first, then the most common areas.
- Progress is the number of finished areas. Real documents only show what the list missed. What they turn up is added to the list and measured, never patched.
- Everything is compared under one fixed setup: Word version, fonts and printer. See [the reference environment](docs/reference-environment.md).

## What "exactly like Word" means

| | Requirement |
| --- | --- |
| **Layout** | Same fonts, line breaks and pages. Every letter, line and object where Word puts it. |
| **PDF** | Zero differing pixels when the same program draws Word's PDF and Quire's. |
| **Screen** | Same layout as the PDF. Text smoothing differs between systems, so pixels don't have to match. |
| **File** | Parts nobody edited survive saving, and Word opens the result without repairs. |

Without a document's fonts, substitutes can match the layout but not the pixels.

## Product decisions

- **Google Docs is the reference for features and UI.** Files stay local and the page uncluttered.
- **Speed:** opening a document feels instant. Aim for 1–4 ms per edit in large documents.
- **Few tests,** only for rules measured in Word and for whatever could lose part of a file.
- **Untouched parts of a file are written back as they were,** including how text is cut into runs, because Word's letter positions depend on it.
- **Fields:** a field's saved result is ordinary text between two marks. Only fields Quire works out itself, such as page numbers, are objects.
- **Pasting into another document** does what Word does by default: styles of the same name stay the document's, missing ones come along.
- **PDF pictures are compressed as Word does it,** so that pixels match.
- **Fonts:** tests use exactly the files Word had. Otherwise Quire uses what's installed, and the layout is the same either way.
- **Rune** is updated often. Check that layout and PDF output don't change.
- **Releases:** Linux x86-64 nightlies. Versioned releases also include Apple Silicon macOS.

## Approved for later

**Offer to install missing fonts** (31 December 2026). A slim bar above the page names them: Install, Details, ✕. Quire goes online only after a click, downloads straight from the publisher and never hosts fonts. Aptos comes from [Microsoft](https://www.microsoft.com/en-us/download/details.aspx?id=106087), open fonts from Google Fonts. For Calibri and Cambria, which only come with Microsoft products, offer **Choose font files…**.
