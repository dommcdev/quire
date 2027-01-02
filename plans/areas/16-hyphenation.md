# 16. Hyphenation
Words divided at a line's end with a hyphen that isn't in the text, and hyphens that are there for it. Typed hyphens: [15](15-line-breaks.md).

## Settings
Shared type: `w:CT_TwipsMeasure/`.
- **Automatic** `w:autoHyphenation` (4% of documents). Absent: off.
- **Zone** `w:hyphenationZone`: twips (in half the files), 360 if absent says the standard; Microsoft: depends on Windows' language. Word 2013 and newer grey it out for new files.
- **Lines in a row** `w:consecutiveHyphenLimit`: 0 to 65535, 0 or absent: no limit. 1 of 613 files.
- **Not capitals** `w:doNotHyphenateCaps`.
- **Not this paragraph** `w:suppressAutoHyphens`. **Not this text** `w:noProof`.
- **Optional hyphen** `w:softHyphen` or U+00AD (3%), which works without any of this; manual hyphenation writes these.
- **Language** of each word: `w:lang` `w:val`, `w:eastAsia`, `w:bidi`.
- **Last line of a page or column** ends in a divided word: `w:compatSetting` `useWord2013TrackBottomHyphenation` (1 in 427 files, 0 in 229; absent counts as 1: the whole line moves; 0: only the word moves) and `allowHyphenationAtTrackBottom` (301; 1: allowed, and the other is ignored).

## Not in the file
- **Dividing points:** word lists and patterns of Microsoft's proofing tools, by language; which languages are installed; fallbacks (en-GB, de-CH, a language without tools, `x-none`); the user's own dictionary; old and new German spelling (Schiffahrt, ck to k-k); Hungarian and others that change letters.
- Shortest word, fewest letters before and after; words with digits, apostrophes, hyphens, capitals, addresses; words across runs; compounds.
- When Word divides instead of moving a word: zone, justified or not, gaps, mode.
- The added hyphen's font, size, colour, kerning; underline through it.
- The option "Use Hyphenation" of the Advanced Typography group ([74](74-print-and-view-options.md)): does it touch this at all?

## Where it can be set
Document: first four. Paragraph: direct, style, defaults, table style. `w:lang` and `w:noProof`: run, styles, defaults, numbering level.

## Works together with
Justified lines and squeezed spaces (17), narrow columns, cells and text beside objects, page ends and widows (23), footnotes, mode, letter spacing, languages (62), headers, captions, tables' autofit.

14 hidden text and hyphens as characters inside a word. 11 underline and colour of the added hyphen. Also 06, 09, 35, 38, 55, 63, 65, 74, as their entries say.

## Extremes
Zone of 0, 1, the column's width and more; limits 1, 2, 65535; a column narrower than a syllable; many optional hyphens in one word, at its start and end, in a row; a word over two pages; a 60-letter word; a whole paragraph in the wrong language; capitals and small capitals; a last line of one syllable.

## Questions for step 2
1. Where does each language divide? Word can list points by command, so they can be collected, not guessed.
2. When does Word divide, depending on zone, alignment, gaps and mode? Does the zone count in mode 15?
3. For each language: the shortest word and the fewest letters before and after the hyphen? Which words are never divided: with digits, apostrophes, typed hyphens or slashes, in capitals, alone in a line, last of a paragraph?
4. How do lines in a row count: across paragraphs, pages, typed hyphens, optional ones?
5. What happens at the end of a page, column, cell and text box for each pair of the two settings and for none?
6. Which language applies when it's missing or has no tools, and does `w:noProof` really stop it?
7. Does `w:doNotHyphenateCaps` also hold for `w:caps` and small capitals?
8. How wide and where is the added hyphen, and is it kerned?
9. Do words divide across runs, with hidden text or a hidden field inside or right behind them, and in headers, notes, boxes, cells, last words of a paragraph?
10. What does U+00AD at a line's end do, with automatic division on and off? Does one in a word or at its start, or a U+2011, stop automatic division in the rest of it?
