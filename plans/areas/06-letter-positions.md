# 06. Letter positions, kerning, ligatures and other font features
Where each letter stands on its line and how that is written to the PDF. Chosen extra spacing is in [10](10-letter-spacing.md), line ends in [15](15-line-breaks.md), stretched lines in [17](17-alignment.md).

## Settings
- **Kerning** `w:kern` (20% of documents): half points, 0 to 3277: letters of this size and larger are kerned. 0 or absent: none. New documents have 2 (1 pt).
- **Ligatures** `w14:ligatures`: `none`, `standard`, `contextual`, `historical`, `discretional`, `standardContextual`, `standardHistorical`, `contextualHistorical`, `standardDiscretional`, `contextualDiscretional`, `historicalDiscretional`, `standardContextualHistorical`, `standardContextualDiscretional`, `standardHistoricalDiscretional`, `contextualHistoricalDiscretional`, `all`. Absent: none. 81 of 613 files, the other features in 2 or 3.
- **Form of digits** `w14:numForm`: `default`, `lining`, `oldStyle`. **Spacing of digits** `w14:numSpacing`: `default`, `proportional`, `tabular`.
- **Stylistic sets** `w14:stylisticSets` with `w14:styleSet`, `w14:id` 1 to 20, `w14:val`. **Contextual alternates** `w14:cntxtAlts`, `w14:val`: `true`, `false`, `1`, `0`.
- **All of these at all:** `w:compatSetting` `enableOpenTypeFeatures` (497 files, 1). Absent or 0: kerning comes from the old `kern` table.
- **Old kerning pairs** `w:useAnsiKerningPairs` (304). **Punctuation isn't kerned** `w:noPunctuationKerning`; Microsoft: on by default when the main editing language is Korean.
- **Kerning of Asian signs** goes with `w:characterSpacingControl` `w:val` `doNotCompress`, `compressPunctuation`, `compressPunctuationAndJapaneseKana` (63).
- **Runs** `w:r` and paragraphs `w:p` with session numbers `w:rsidR`, `w:rsidRPr`, `w:rsidDel`, `w:rsidP`, `w:rsidRDefault`. They look harmless, but they decide where Word cuts text, which moves letters by a dot. Whether marks of the spelling check between runs, `w:proofErr` `w:type` `spellStart`, `spellEnd`, `gramStart`, `gramEnd`, do so too isn't known, nor whether the check's own state does: `w:proofState` `w:spelling`, `w:grammar` (`clean`, `dirty`), `w:hideSpellingErrors`, `w:hideGrammaticalErrors`.
- **Links** `w:hyperlink` around runs: do `r:id`, `w:anchor`, `w:docLocation`, `w:tgtFrame`, `w:tooltip` or `w:history` keep two neighbouring links apart?

## Not in the file
- **Rounding to printer dots:** starting widths, the correction along a line, its windows, and what starts it afresh (tabs, fields, objects, marks without width).
- **Cuts** into pieces of PDF text: runs, equal neighbours joined, hyphens, dashes, `\` and `™`, spaces at a start, 125 letters, 256 or 512 characters, 508- and 512-character stretches, leaders every 32.
- **Shaping:** `GSUB` and `GPOS`: `liga`, `clig`, `dlig`, `hlig`, `calt`, `ccmp`, `locl`, `rlig`, `mark`, `mkmk`, `kern`, `lnum`, `onum`, `pnum`, `tnum`, `ss01` to `ss20`. Language systems (Romanian, Turkish, Serbian, Dutch). Fonts with only `kern`, only `GPOS`, both or neither; replaced fonts.
- Kerning across runs, across fields, with spaces, with the hyphen that Word adds, and between languages.
- Typed ligature letters (U+FB00 to U+FB06), combining marks, letters in composed or taken-apart form.
- PDF numbers: size, `Tc`, `TJ`, `/Widths`, text matrix, which letters a subset contains and in what order things are drawn.
- Word's options "Use Advanced Typography", "Use subpixel positioning" and "Optimize character positioning for layout" ([74](74-print-and-view-options.md)).

## Where it can be set
Direct, character and paragraph style, defaults, numbering level, table style. `enableOpenTypeFeatures` for the document.

## Works together with
Mode (2): old modes kern by the old table. Size (1, 4). Letter spacing turns ligatures off (10). Small capitals (9), width (10), justified lines (17), tabs (19), hyphens (16), language (62), right-to-left and Indic text, where shaping isn't optional (64, 65).

Also 05, 07, 08, 11, 12, 13, 14, 15, 28, 34, 63, as their entries say.

## Extremes
A limit just at, above and below the letters' size, and 0, 1, 3277, 3278; letters of 1 and 1638 pt; one letter per run for a whole line; a row of 10,000 characters without a space; negative and very large kerns; a ligature split between two runs, colours or languages; fonts with their own odd features; three marks on one letter.

## Questions for step 2
1. Exactly which pairs of settings let letters of two runs kern, join or share rounding? Language, hidden text and session numbers?
2. Which table gives the pair's value in each mode, with each setting, for installed, replaced and embedded fonts?
3. Is the size compared with `w:kern` the nominal, the small-capital or the raised size?
4. Which features does each value of `w14:ligatures`, `w14:numForm`, `w14:numSpacing` turn on, and which are always on?
5. Do features change line breaks, or only print?
6. What does `w14:cntxtAlts` do alone and with `contextual`?
7. What does a style set above 20, doubled or missing in the font do?
8. Are punctuation and Asian letters kerned with `w:noPunctuationKerning` on, off and absent, by language?
9. What starts the rounding afresh, and where does Word cut, in headers, notes, cells, boxes and columns?
10. Does `w:useAnsiKerningPairs` change letters beyond ANSI?
11. How are marks placed in fonts with and without `mark`?
12. Which marks between two runs cut text: field edges, links with the same or another target, bookmarks, comments, permissions, controls, `w:lastRenderedPageBreak`, `w:proofErr`?
13. Does the spelling check cut text by itself when the file has no `w:proofErr`: `w:proofState` clean or dirty, errors hidden, no tools for the language?
14. Is a file without `w:docDefaults` kerned and given ligatures whatever `w:kern` says, as earlier notes found?
