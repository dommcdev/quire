# 71. Imported content
Other files and web pages inside a document: what Word brings in, when, and how it looks. Fields in general are [58](58-page-numbers-dates-fields.md), linked and embedded objects [69](69-embedded-objects.md), pictures [52](52-picture-formats.md).

## Settings
Shared types: `w:CT_Rel/` (`r:id`), `w:CT_Divs/`, `w:CT_TwipsMeasure/`, `w:CT_SignedTwipsMeasure/`, `w:CT_PixelsMeasure/` (`w:val`).

**Imported file**, `w:altChunk` `r:id`, where a paragraph or table could stand. Word turns it into ordinary content on opening and never writes it back.
- `w:altChunkPr` > `w:matchSrc` on, off: keep the source's look. Absent: off.
- Kinds Word reads: Word document, macro document, template, macro template, RTF, HTML, XHTML, web archive (MHT), plain text, XML (Word's flat XML, or any other). By the content type, not by the file's ending.

**Subdocument**, `w:subDoc` `r:id`: a part of a master document, always a file outside. Each stands in a section of its own.

**Included by a field**
- `INCLUDETEXT` (old: `INCLUDE`) file, bookmark: `\!` keep the source's field results, `\c` converter, `\n` namespaces, `\t` XSL file, `\x` XPath; Word ignores `\e` and `\m`.
- `INCLUDEPICTURE` file: `\c` filter, `\d` don't store the picture in the document, `\x` and `\y` take width and height from the source.
- `RD` names a file for contents and indexes ([59](59-contents-references-captions-indexes.md)).

**Blocks of a web page**, in the web settings `w:webSettings`
- `w:divs`, `w:divsChild` > `w:div` `w:id` (not 0), named by `w:divId` in a paragraph or a row (1 of 613 files).
- `w:marLeft`, `w:marRight`, `w:marTop`, `w:marBottom` in twips, may be negative.
- `w:divBdr`: `w:top`, `w:left`, `w:bottom`, `w:right`, as in [22](22-paragraph-borders.md).
- `w:blockQuote`, `w:bodyDiv`: on, off. Both on: `w:bodyDiv` counts for a block at the top level.

**Frames of a web page** (frames pages)
- `w:frameset`, nested, and `w:frame`; an empty set counts as one frame.
- `w:sz`: `n*` (1 to 32767), `n%` (1 to 500) or pixels; absent `1*`. `w:frameLayout` `rows`, `cols`, `none`; absent: none.
- `w:framesetSplitbar`: `w:w`, `w:color`, `w:noBorder`, `w:flatBorders`.
- `w:sourceFileName` `r:id`, `w:src`, `w:name`, `w:marW`, `w:marH` in pixels, `w:scrollbar` `on`, `off`, `auto`, `w:noResizeAllowed`, `w:linkedToFile`.
- `w:pixelsPerInch`, 0 to 1023, turns pixels into inches.

## Not in the file
- When Word reads each source: on opening, before printing, or only when asked. The stored result otherwise.
- Rules for meeting styles of the same name, lists, theme, defaults, compatibility mode, notes, headers, page size.
- Whether an import adds an empty paragraph or joins the one beside it.
- Word's reading of HTML and CSS: default sizes and margins, units, tables, lists, pictures, fonts. Reading of plain text: character set, line ends, font.
- Converters installed; security settings that block files from elsewhere or old formats; no network.
- Whether blocks of a web page count outside Web Layout.

## Where it can be set
`w:altChunk` in the body, cells, headers, footers, notes, comments, text boxes, content controls. Word itself never writes it; programs that assemble documents do. Word: Insert > Object > Text from File (becomes ordinary text), its "Insert as Link" (`INCLUDETEXT`), Insert > Picture > Link to File; Outlining > Show Document (subdocuments). Blocks come from opened web pages and pasted mail.

## Works together with
- 25 whose styles and defaults win. 27 lists of both go on or start again. 2 which mode applies. 40 sections and their breaks. 39, 41 page size and headers of the source. 47 notes of both counted together.
- 28, 32 imported tables. 35 rows that name a block. 48, 52 pictures. 58 fields inside, updating. 59 contents over subdocuments. 61 import inside a change.
- 18, 21, 22 margins and borders of blocks beside the paragraph's own; 23 blocks over a page end.
- 5, 15 plain text and its font. 60 an import in a control. 70 `.doc` with subdocuments and blocks. 74 links updated on opening or before printing.

## Extremes
- Source missing, empty, damaged, encrypted, of a kind unlike its content type; importing itself; an import in an import, 10 deep.
- Import alone in a cell, as the last thing in the document, between two items of a list, next to a section break.
- Source with only a table, other paper, columns, headers, notes, macros, tracked changes, its own theme, no styles.
- HTML without `html` or `body`, with CSS in the head and in a linked file, with scripts, floats, 1,000 nested tables. Text of 10 MB, with no line end, in UTF-8 with and without mark, UTF-16, Windows-1252.
- Subdocument locked, closed, moved. Bookmark that doesn't exist, covers half a table, or a whole file.
- Blocks 20 deep; `w:divId` with no block; negative margins wider than the page; a block round half a list or some rows.
- Frames page with no source, sizes that add up to more than the window.

## Questions for step 2
1. What does `w:altChunk` become for each kind of content, and which kinds does Word refuse? What prints then?
2. Whose styles, defaults, theme, lists and mode win, with `w:matchSrc` on, off and absent?
3. Which paragraphs, marks and sections does an import add or swallow, in each place where it may stand?
4. Do page size, headers, footers, notes and comments of the source come along?
5. How does Word turn HTML into paragraphs: sizes, spacing, lists, tables, pictures, units?
6. How is plain text read: character set, font, line ends, tabs?
7. What prints for `w:subDoc` in the reference setup: the text, or a link's line? With which sections?
8. Does Word read the source of `INCLUDETEXT` and `INCLUDEPICTURE` again on opening or printing, or print what's stored? What if it's gone?
9. What do `\!`, `\c`, `\d`, `\x`, `\y` and `\t` change in the result?
10. Do margins and borders of `w:div` change paragraphs and rows in print? How do nested ones add up, and with the paragraph's own?
11. What do `w:blockQuote` and `w:bodyDiv` change?
12. What prints for a document with a frameset?
