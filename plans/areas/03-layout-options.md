# 03. Layout options for old versions
The switches of File > Options > Advanced > Layout Options, and hidden ones. Here: the list, whether each still works and in which mode. What each does is measured in the area named after it. `w:compatibilityMode` itself is [02](02-compatibility-modes.md).

## Settings
All are children of `w:compat` with `w:val` on or off; absent means off. Numbers: files of 906 that have it. What the standard says is in short after each.

**Listed by Word in every mode**
- `w:spaceForUL` (99): more depth under underlined Asian text. 11, 20, 63
- `w:balanceSingleByteDoubleByteWidth` (101): half and full width 1 to 2 in fixed-pitch fonts. 63
- `w:doNotLeaveBackslashAlone` (103): backslash as yen sign; the reference Word lists it without Japanese support. 14, 63
- `w:noExtraLineSpacing` (0): don't centre lines of exact height. 20
- `w:doNotExpandShiftReturn` (89): don't stretch a line that ends with a line break. 17
- `w:doNotUseHTMLParagraphAutoSpacing` (79): fixed amounts for automatic spacing. 21
- `w:ulTrailSpace` (123): underline spaces at a line's end. 11
- `w:suppressBottomSpacing` (2): no extra line height at a page's bottom. 20
- `w:suppressTopSpacing` (0): no extra line height at a page's top, exact and at least. 20
- `w:adjustLineHeightInTable` (93): line grid in cells too. 45
- `w:applyBreakingRules` (7): old breaks for Ethiopic and Amharic; Microsoft says Word may turn it on by itself. 15, 65

- The two hyphenation settings `useWord2013TrackBottomHyphenation` and `allowHyphenationAtTrackBottom`, listed below. 16

**Only for older modes, as far as Word's own list shows** (13 options in mode 15, 69 in mode 11)
- Text: `w:usePrinterMetrics` (8) 1, 4 · `w:wpSpaceWidth` space as wide as (ascent + descent) / 3, 4 · `w:subFontBySize` substitute only if it has the size, 5 · `w:useAnsiKerningPairs` (304) 6 · `w:truncateFontHeightsLikeWP6` cut heights to whole pixels, 7 · `w:noSpaceRaiseLower` raised and lowered text doesn't make lines taller, 8, 20 · `w:mwSmallCaps` sizes 7, 9, 10, 12, 14, 18, 24, 36 …, 9 · `w:spacingInWholePoints` 10 · `w:printColBlack` colours print black, 11 · `w:underlineTabInNumList` (42) 11, 27
- Lines and paragraphs: `w:wrapTrailSpaces` 15 · `w:lineWrapLikeWord6` Asian punctuation at a line's end isn't squeezed to fit, 63 · `w:wpJustification` fit into a width 281/7200 larger, then squeeze the spaces, 17 · `w:forgetLastTabAlignment` (51) 17, 19 · `w:noTabHangInd` (2) no tab stop at a hanging indent, 19 · `w:doNotUseIndentAsNumberingTabStop` (305) 19, 27 · `w:useNormalStyleForList` (303) 27 · `w:doNotSuppressIndentation` (303) 18, 50 · `w:noLeading` (3) no gap of the font between lines, 4, 20 · `w:suppressSpacingAtTopOfPage` (0) no extra line height at a page's top, for at least only, named after Word 5 for the Mac, 20 · `w:suppressTopSpacingWP` lines as high as the letter size + 2 pt, 20 · `w:suppressSpBfAfterPgBrk` 21 · `w:allowSpaceOfSameStyleInTable` (303) no contextual spacing in cells, 21 · `w:doNotSuppressParagraphBorders` (8) 22, 24 · `w:swapBordersFacingPages` 22 · `w:splitPgBreakAndParaMark` (304) 23 · `w:showBreaksInFrames` 24
- Asian text (63): `w:useFELayout` (152) · `w:useWord97LineBreakRules` (53) · `w:useAltKinsokuLineBreakRules` (304) · `w:doNotUseEastAsianBreakRules` (108) and `w:doNotWrapTextWithPunct` (108), both with the character grid, 45 · `w:autoSpaceLikeWord95` (2) · `w:displayHangulFixedWidth` (303) · `w:doNotSnapToGridInCell` (97) 45
- Tables: `w:alignTablesRowByRow` (52), `w:layoutRawTableWidth` (51), `w:layoutTableRowsApart` (51), `w:growAutofit` (161), `w:doNotAutofitConstrainedTables` (304), `w:autofitToFirstFixedWidthCell` (303) 28 · `w:doNotVertAlignCellWithSp` (304) 30 · `w:useSingleBorderforContiguousCells` 32 · `w:useWord2002TableStyleRules` (160) 34 · `w:doNotBreakWrappedTables` (99), `w:doNotBreakConstrainedForcedTable` (304) 35, 37
- Pages and objects: `w:printBodyTextBeforeHeader` 41 · `w:noColumnBalance`, `w:cachedColBalance` (304) 42 · `w:footnoteLayoutLikeWW8` (52) 47 · `w:shapeLayoutLikeWW8` (59) 50 · `w:doNotVertAlignInTxbx` (303) 55 · `w:convMailMergeEsc` only how a merge's data is read, 58
- `w:selectFldWithFirstOrLastChar` (97) only changes selecting.

**Newer ones**, as `w:compatSetting` with `w:name`, `w:uri` and `w:val`: `overrideTableStyleFontSizeAndJustification` (497 with 1) 34 · `enableOpenTypeFeatures` (497) 6 · `doNotFlipMirrorIndents` (497) 18 · `differentiateMultirowTableHeaders` (408) 34 · `useWord2013TrackBottomHyphenation` (427 with 1, 229 with 0) and `allowHyphenationAtTrackBottom` (301) 16 · `allowTextAfterFloatingTableBreak` 37 · `usePre2018iOSMacLayout`: old Mac font measurements, also on Windows; in Microsoft's notes only, missing from the list of items. 4

## Not in the file
- Which options each mode turns on by itself, and the defaults new files get from a language or version of Word. An empty file switched to mode 11 in today's Word shows these as on: both hyphenation settings, `w:allowSpaceOfSameStyleInTable`, `w:doNotAutofitConstrainedTables`, `w:doNotBreakConstrainedForcedTable`, `w:doNotUseIndentAsNumberingTabStop`, `w:displayHangulFixedWidth`, `w:doNotVertAlignInTxbx`, `w:doNotVertAlignCellWithSp`, `w:splitPgBreakAndParaMark`, `w:cachedColBalance`, `w:useNormalStyleForList`, `w:useAltKinsokuLineBreakRules`, `w:doNotSuppressIndentation`, `w:useAnsiKerningPairs`, `w:autofitToFirstFixedWidthCell`, OpenType features off, mirrored indents swapped, and the table style rules of Word 2010 and of 2002 to 2007.
- Options not seen in Word's list for mode 11, so only a file can hold them: `w:useFELayout`, `w:wpSpaceWidth`, `w:doNotSuppressParagraphBorders`, `allowTextAfterFloatingTableBreak`, `usePre2018iOSMacLayout`.
- "Lay out this document as if created in": Word 2010 and older offered sets of these options.
- Options of the program, not the file: 01, 11 (background and hidden text in print), 64 (digits).

## Where it can be set
Only `w:compat` of the document's settings. Files from .doc carry the same as bits ([70](70-old-doc-files.md)).

## Works together with
The mode: the same option can be ignored in 15 and obeyed in 11. The options with each other: `w:doNotSuppressParagraphBorders` needs `w:doNotSuppressIndentation`, by Microsoft's notes; `allowHyphenationAtTrackBottom` beats `useWord2013TrackBottomHyphenation`; `w:noTabHangInd` makes `w:doNotUseIndentAsNumberingTabStop` pointless.

Also 04, 28, 29, 30, 32, 34, 35, 36, 37, 39, 40, 41, 42, 43, 45, 47, 48, 49, 51, 53, 54, 55, 56, 58, 68, 70, as their entries say.

## Extremes
All on; all off; the usual set of files saved by Word 2003 (the 303 to 305 above); an option given twice; `w:compat` empty or missing; the same setting under another `w:uri`.

## Questions for step 2
1. For each option and each mode: does it change anything in today's Word? Each needs a document where it must show.
2. For each option: does Word do what the standard says, what Microsoft's notes say, or something else? The notes already contradict at least five descriptions.
3. What does the absence of each `w:compatSetting` mean in each mode?
4. Which options change each other?
5. Does Word turn any on or off by itself, by language or content?
6. Does `usePre2018iOSMacLayout` change anything on Windows?
