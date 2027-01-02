# 61. Tracked changes and comments
Inserted, deleted, moved and reformatted text, comments, and how markup prints. Ink is 69.

## Settings
Shared types: `w:CT_TrackChange/`, `w:CT_RunTrackChange/`, `w:CT_Markup/`, `w:CT_MarkupRange/`, `w:CT_MoveBookmark/`, `w:CT_MathCtrlMove/`, `w14:CT_OnOff/`; attributes `w:id`, `w:author` (required; decides the colour), `w:date`, `w16du:dateUtc`. Changes of every kind are rare in our documents (0.2% to 0.3%), but always matter where they occur.
- **Inserted**, `w:ins`: text, paragraph mark, table row, numbering, math sign. **Deleted**, `w:del` with `w:delText`, `w:delInstrText`: the same.
- **Moved**, `w:moveFrom`, `w:moveTo`, with `w:moveFromRangeStart`, `w:moveFromRangeEnd`, `w:moveToRangeStart`, `w:moveToRangeEnd` (`w:name`, `w:colFirst`, `w:colLast`, `w:displacedByCustomXml` `next`, `prev`). On paragraph marks Word ignores them (Microsoft's note); in equations it treats them as insert and delete.
- **Cells**, `w:cellIns`, `w:cellDel`, `w:cellMerge` with `w:vMerge`, `w:vMergeOrig` `cont`, `rest`.
- **Old settings kept**: `w:rPrChange`, `w:pPrChange`, `w:sectPrChange` (an old `w:sectPr` that holds only what differs), `w:tblPrChange`, `w:tblPrExChange`, `w:trPrChange`, `w:tcPrChange`, `w:tblGridChange` (old `w:tblGrid`), `w:numberingChange` `w:original` (old number text).
- **Around controls**: `w:customXmlInsRangeStart`, `w:customXmlInsRangeEnd`, `w:customXmlDelRangeStart`, `w:customXmlDelRangeEnd`, `w:customXmlMoveFromRangeStart`, `w:customXmlMoveFromRangeEnd`, `w:customXmlMoveToRangeStart`, `w:customXmlMoveToRangeEnd`.
- **Editing conflicts**: `w14:conflictMode` `w14:val` `true`, `false`, `1`, `0`; `w14:conflictIns`, `w14:conflictDel`, `w14:customXmlConflictInsRangeStart`, `w14:customXmlConflictInsRangeEnd`, `w14:customXmlConflictDelRangeStart`, `w14:customXmlConflictDelRangeEnd`.
- **Comments**, `w:comments`, `w:comment` with `w:initials` (at most 9), `w:author`; `w:commentRangeStart`, `w:commentRangeEnd`, `w:commentReference`, `w:annotationRef`. Ignored in headers, notes and text boxes. Replies and done: `w15:commentsEx`, `w15:commentEx` (`w15:paraId`, `w15:paraIdParent`, `w15:done`), `w14:paraId` on `w:p`, `w16cid:commentsIds`, `w16cid:commentId` (`w16cid:paraId`, `w16cid:durableId`), `w16cex:commentsExtensible`, `w16cex:commentExtensible` (`w16cex:durableId`, `w16cex:dateUtc`, `w16cex:intelligentPlaceholder`).
- **Tasks on comments**, `t:Tasks` > `t:Task`: `t:Comment`, `t:Assign` with `userName`, `t:SetTitle` `title`, `t:Schedule` `startDate` `dueDate`, `t:Progress` `percentComplete`, `t:Priority` `value`.
- **People**, `w15:people`, `w15:person` `w15:author`, `w15:presenceInfo` `w15:providerId`, `w15:userId`.
- **What is shown**, `w:revisionView`: `w:markup`, `w:comments`, `w:insDel`, `w:formatting`, `w:inkAnnotations`: on, off. Absent: on.
- **Recording**, `w:trackRevisions`, `w:doNotTrackMoves`, `w:doNotTrackFormatting`; `w:removePersonalInformation`, `w:removeDateAndTime` (names and dates vanish, so colours may change).
- **Areas others may edit**, `w:permStart` (`w:id`, `w:ed`, `w:edGrp` `none`, `everyone`, `administrators`, `contributors`, `editors`, `owners`, `current`, `w:colFirst`, `w:colLast`, `w:displacedByCustomXml`), `w:permEnd`; `w:documentProtection` `w:edit` `none`, `readOnly`, `comments`, `trackedChanges`, `forms`, `w:enforcement`: coloured brackets on screen.
- **Spelling marks**, `w:proofErr` `w:type` `spellStart`, `spellEnd`, `gramStart`, `gramEnd`: no line on paper; whether they split text is to be checked.
- **Fixed reading pages for ink**, `w:readModeInkLockDown`: `w:actualPg`, `w:w`, `w:h`, `w:fontSz`.

## Not in the file
- **With markup or without**, and which view (Simple, All, None, Original): [74](74-print-and-view-options.md).
- **Look** (Word Options > Track Changes > Advanced), kept per user: insertions (none, colour only, bold, italic, underline, double underline, strikethrough, double strikethrough), deletions and moved text also hidden, caret, number sign, colour by author or fixed, changed lines (left, right, outside border, none), comment colour, cells (inserted light blue, deleted pink, merged light yellow, split light orange), formatting.
- The reference Word has: insertions underlined, deletions struck through, both by author; moves green, doubly struck through and doubly underlined; bars at the outside border; formatting unmarked.
- **Balloons**: for all changes, for none, or for comments and formatting (reference Word); width in inches (3.7) or percent; left or right margin; lines to the text (on); paper in printing: Auto, Preserve (reference Word), Force landscape. Also which kinds and whose changes are shown (Show Markup: insertions and deletions, formatting, people, highlight updates, other authors, ink).
- With markup Word shrinks the page to make room for balloons; by how much.
- Order of colours for authors; texts such as "Formatted:", "Deleted:" in Word's language.

## Where it can be set
Text and paragraphs everywhere except in comments; not in table styles. Word doesn't support an insertion inside an insertion, a deletion inside a deletion or a move inside a move.

## Works together with
- All areas: with "no markup" the document must lay out as if all changes were accepted, which includes joined paragraphs, removed rows and cells, old sections. [28](28-table-widths.md), [31](31-merged-cells.md), [34](34-table-styles.md) bands. 27 numbers of deleted paragraphs. 21 to 23 joined paragraphs. [58](58-page-numbers-dates-fields.md) changed field codes. [47](47-notes.md) deleted notes and numbers. [39](39-paper-margins.md) scaled pages. [40](40-sections-breaks.md) deleted section marks. 66 changes in equations. 48, 49 deleted pictures. [44](44-line-numbers.md) margin. 11 underline and strike drawn by markup.
- Also 25, 26, 32, 33, 41, 42, 55, 59, 60, 69, 71, 72, 74, as their entries say.

## Extremes
- Everything deleted; a deleted paragraph mark before a table, at a section end, at the end of a cell, of the document; a whole table deleted; only some cells.
- Inserted and deleted by two people on the same text (`w:del` or `w:moveFrom` inside `w:ins`); a move with one half missing; same author with other dates; 50 authors; empty author.
- Old settings naming a missing style; change of paper size, of columns, of list.
- Comment on nothing, on a table, across pages, with pictures, longer than a page, 100 on a page; range with no start or end; no comment for the ID.
- Modes 15 to 11, `.doc`.

## Questions for step 2
1. Does the reference setup print with markup or without, and does `w:revisionView` change it?
2. Without markup, which settings does a paragraph get when its mark was deleted: its own or the next one's?
3. What remains of a deleted row, cell, table, field, note, picture, page break, section end, without markup?
4. Do deleted numbered paragraphs count, with and without markup?
5. With markup: how is the page scaled and where do balloons, lines and bars stand?
6. Which colour does each author get, in which order?
7. How do deleted letters take part in line breaks and justification with markup?
8. How do bars beside changed lines stand with columns, tables, mirrored pages?
9. How are comments laid out in the margin, with replies, done ones, names mentioned by @, lists, tables and pictures, and what if they don't fit?
10. How are `w:cellIns`, `w:cellDel` and `w:cellMerge` laid out, in both cases?
11. → [06](06-letter-positions.md), question 12.
12. Is a move shown as such in tables and equations?
13. Which old settings count for a page when "original" is printed?
14. Do conflict marks print like normal changes?
15. Does `w:removePersonalInformation` change colours?
16. Does the locked reading layout for ink affect print?
17. Does a printed comment show its task: who, until when, done?
18. With markup: does a note whose reference is deleted still print, and does it take a number?
19. Where do balloons, lines and bars stand for changes in headers, footers, notes and text boxes?
