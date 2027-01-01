# 24. Frames and drop caps
Paragraphs set aside in a frame, large first letters. Text boxes: 55. Floating tables: 37. Web frames (`w:frameset`), which show other files: 70.

## Settings
**On `w:framePr`** (6% of documents); paragraphs with the same attributes share a frame:
- **Drop cap** `w:dropCap`: `none`, `drop`, `margin`; `w:lines` 1 to 10.
- **Size** `w:w` and `w:h` twips, h 1 to 31680, 0 or absent: by content; `w:hRule`: `auto`, `exact`, `atLeast` (Microsoft: `atLeast` when `w:h` is given without a rule).
- **Distance to text** `w:hSpace`, `w:vSpace` twips.
- **Wrapping** `w:wrap`: `auto`, `notBeside`, `around`, `tight`, `through`, `none`. Microsoft: `none` and `notBeside` differ.
- **Place** `w:hAnchor`, `w:vAnchor`: `text`, `margin`, `page` (Microsoft: `text` if absent; `hAnchor` always counts from the left); `w:x`, `w:y` twips, negative allowed; `w:xAlign`: `left`, `center`, `right`, `inside`, `outside`; `w:yAlign`: `inline`, `top`, `center`, `bottom`, `inside`, `outside`. Alignment beats numbers.
- **Anchor lock** `w:anchorLock`: editing only.

**Text direction** in a frame `w:textDirection` `w:val`: `lrTb`, `tbRl`, `btLr`, `lrTbV`, `tbLrV`, `tbRlV`, and newer names `tb`, `rl`, `lr`, `tbV`, `rlV`, `lrV`; Microsoft: on paragraphs only used inside frames. **No overlap** `w:suppressOverlap`.
**Old options:** `w:showBreaksInFrames`, `w:doNotSuppressParagraphBorders` (8).


## Not in the file
- Which paragraph a frame belongs to (the next one outside frames) and which line it stands at; what happens when it moves to another page.
- Width by content; the smallest lane beside a frame; who wraps.
- Drop cap: the dialog sets letter size and exact line height to fill the lines, as plain formatting. How the letter stands against the lines, and how much text goes beside it.
- Borders and shading of a frame; how they widen it. Frames become text boxes in some conversions.

## Where it can be set
Paragraph, paragraph style (Word writes it there, though Microsoft's notes say it isn't allowed). Not in table styles.

## Works together with
Paragraph borders (22), indents and spacing inside (18, 21), line height (20), page breaks (23), columns (42), tables beside and inside, floating objects (49, 50), headers, where page numbers often stand in frames (41), right-to-left (64), vertical text (38), footnotes, line numbers (44), mode.

27 numbers in and beside frames. Also 07, 19, 39, 40, 70, as their entries say.

## Extremes
Wider and higher than the page; 1 twip; 0; far outside the paper; x and y negative; ten frames at one place; a frame as the last thing in the document, before a table, a section or page break; in a cell, header, note, text box, column; empty; drop caps of 1, 2, 10 and 11 lines, of several letters, a picture or an empty paragraph, beside a paragraph shorter than the cap, on a page's last lines.

## Questions for step 2
1. Which attributes must agree for one frame, and do styles, borders or an empty paragraph split it?
2. Place and size for each anchor, alignment and rule, on odd and even pages, in columns and cells?
3. How does text go around for each value of `w:wrap`, and what's the narrowest lane?
4. Where does a frame go that no longer fits the page?
5. How wide is a frame without `w:w`?
6. How are drop caps placed, by lines, spacing, font, side and paragraph length?
7. What do two frames, or a frame and a floating object, do to each other, with and without `w:suppressOverlap`?
8. How do borders, shading, distance and indents make it larger?
9. What do the 12 text directions do in a frame?
10. What do a line, column and page break and `w:pageBreakBefore` do inside a frame, with and without `w:showBreaksInFrames`: split it, push text out, nothing?
11. What is cut off in a frame of exact height, and what happens to lines, borders and pictures that don't fit?
12. Do numbered paragraphs in a frame count with the list around it, and where do number and text stand beside a frame and right after a drop cap?
