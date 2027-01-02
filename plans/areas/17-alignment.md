# 17. Alignment
Left, centred, right, justified and distributed lines, and how the spare room is shared out. Table alignment is 28, a line's height 20, shapes' text 55.

## Settings
- **Alignment** `w:jc` `w:val`: `left` or `start` (92% of documents), `center` (79%), `right` or `end` (32%), `both` justified (55%), `distribute` (3 files), `lowKashida` (9), `mediumKashida`, `highKashida`, `thaiDistribute` (2), `numTab`. Absent: left. In right-to-left paragraphs (`w:bidi`) `left` and `right` change sides, in transitional files at least.
- **Lines that end with a break** `w:doNotExpandShiftReturn` (89 files). **Like WordPerfect** `w:wpJustification`. **Last tab** `w:forgetLastTabAlignment` (51).

## Not in the file
- Sharing: which gaps grow (spaces, letters, Asian text, marks), by how much, in which units, who gets the rest. Gaps after kerning, between runs, beside symbols and fields.
- Mode 15 also squeezes spaces to take one more word, up to a quarter in earlier notes.
- Which lines aren't stretched: last, before a page or column break, with a tab, beside objects.
- What counts as the line's width: spaces at the end and the start, hidden text, hanging punctuation, hyphens, letter spacing.
- Centring: odd dots, indents, text wider than the line. Lines without any space.
- Kashida: where Arabic letters stretch (64). Thai and distributed text: 65, 63.
- The option "Use Smart Justification" of the Advanced Typography group ([74](74-print-and-view-options.md)).

## Where it can be set
Direct, paragraph style, defaults, table style with its conditions (34 has a rule about left), numbering level (only for the text, not the label), frames, `w:ptab`.

## Works together with
Indents (18), tabs (19), line breaks (15), hyphenation (16), columns (42), wrapped objects (50), pictures in line, equations on lines of their own, line grid (45), right-to-left (64), vertical text (38), numbers and bullets (27).

23 is the last line before a page end stretched. Also 06, 10, 11, 12, 22, 26, 37, 55, 63, 65, 74, as their entries say.

## Extremes
One letter, one word, no spaces; only spaces; a line full to the last unit; text wider than its line; negative indents; a line 20 inches long; one gap of several inches; spaces of 1 pt beside letters of 72; 20 spaces in a row; no-break, en, em and thin spaces; a tab in a justified line; a centred line of spaces.

## Questions for step 2
1. What are the exact widths of gaps in a justified line, by mode, with several sizes, fonts and kinds of space?
2. Exactly when is a line squeezed, and by how much at most? In all places alike?
3. Which lines count as last? After line, page, column and section breaks, in cells?
4. How do `both` and `distribute` treat Latin, Asian and mixed lines?
5. What does a tab do to a justified, centred and right-aligned line?
6. Which spaces at the start and end count when centring, in each mode?
7. Where does text start that's wider than its line, for each alignment?
8. What does `numTab` do? `start` and `end` in transitional files and with `w:bidi`?
9. Do the three old options work, and in which mode?
10. Does `auto` spacing between Asian and Latin grow with the gaps?
