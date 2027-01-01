# 02. Compatibility modes 15, 14, 12, 11 and none
Which set of layout rules a document gets, and everything about the file as a whole that decides it. Single options for old versions are in [03](03-layout-options.md).

## Settings
- **Mode:** `w:compatSetting` with `w:name` `compatibilityMode`, `w:uri` `http://schemas.microsoft.com/office/word` and `w:val`: 15 (422 of 906 files), 14 (97), 12 (44), 11 (7 by setting, 293 as .doc), none (41). Microsoft: no setting means 12, and Word 2010 ignores 15. Other numbers (10, 13, 16, 0, empty) aren't described.
- **Strict or transitional:** `w:conformance` on `w:document`: `strict`, `transitional`, absent. Strict files use other namespaces, `w:start` and `w:end`, and units.
- **Upgrade on opening** `w:forceUpgrade`: no mode is described for it.
- **Buttons of old versions** `w:uiCompat97To2003`: only said to hide features.
- **On and off** in general (`w:val` of every switch): `1`, `true`, `on`, `0`, `false`, `off`, and no value, which means on unless the element says otherwise.
- Containers: `w:settings`, `w:document`, `w:body`. A missing settings part counts as no mode.
- **Imported content** `w:altChunk` with `r:id`: HTML, MHT, RTF, text, DOC or DOCX inside the file, turned into ordinary paragraphs on opening.

## Not in the file
- Markup compatibility: `mc:AlternateContent`, `mc:Choice` with `Requires`, `mc:Fallback`, `mc:Ignorable`, `mc:ProcessContent`, `mc:MustUnderstand`. Which branch Word takes decides what is drawn.
- Elements Word reads that are missing from our list of items: `w:smartTag` with `w:smartTagPr` around runs (6 of 613 files, from Word 2003; the text inside must not be lost), `w:smartTagType`, `w:doNotEmbedSmartTags`, `w:saveSmartTagsAsXml`. Others are in 03, 22 and 27.
- Unknown elements and attributes, wrong order, doubled elements, and what Word repairs silently.
- "Maintain compatibility with previous versions" when saving. A template (.dotx), macro file (.docm, .dotm), flat XML, .doc, RTF and ODT opened in Word: which mode each gets.
- Word for Mac and for the web may differ. Only Word for Windows is the reference.

## Where it can be set
`word/settings.xml` of the document. The attached template and glossary have their own, which shouldn't count.

## Works together with
Known or suspected to change with the mode: spaces squeezed in justified lines (17), kerning (6), space at a page's top and the paragraph mark after a page break (21, 23), keep with next (23), spaces at a centred line's start, old tab rules (19, 27), hyphenation (16), table widths and borders (28, 32), exact rows, wrapping (50), footnotes (47), highlight colours (11), Asian punctuation (63), text boxes (55), long-run cuts in the PDF (6).

Also 13, 15, 34, 35, 36, 39, 40, 42, 45, 48, 49, 53, 56, 57, 66, 67, 68, 69, 70, as their entries say.

## Extremes
The same document in all five modes; 15 with every old option on; two `compatibilityMode` settings that disagree; another `w:uri`; mode 15 in a strict file; a transitional file that says strict; an empty settings part; `altChunk` with styles of the same names; features newer than the mode.

## Questions for step 2
1. Which mode does Word use for none, 10, 13, 16, 0, an empty value, doubled settings and another `w:uri`? Does a missing settings part differ from missing mode?
2. Is none really the same as 12 everywhere?
3. For each area: which results differ between 11, 12, 14 and 15 when nothing else changes? This needs one common set of documents run in all modes.
4. Does strict change anything beyond names and units: defaults, `w:val` of switches, percentages?
5. Which `mc:Choice` does Word take, for which namespaces, nested ones and doubled ones too?
6. Do `w:uiCompat97To2003` and `w:forceUpgrade` change layout?
7. What does `altChunk` become for each kind of content, whose styles win, and which mode applies to it?
8. Which mode does a template's, .docm's, flat XML's or ODT's content get?
9. Unknown elements, `w:smartTag`, a wrong order, a cell without a paragraph, missing parts: does Word open the file without a word, keep the text inside, or refuse?
10. What does an old mode do with settings newer than itself: `w14:` effects, DrawingML shapes, charts, newer number formats?
11. Which of two doubled elements or attributes counts, and what becomes of a value of the wrong type?
