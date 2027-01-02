# 59. Contents, cross-references, captions, indexes
Fields that gather or repeat text from elsewhere in the document, the bookmarks they use, and sources. How fields are written, updated and formatted is [58](58-page-numbers-dates-fields.md).

## Settings
Shared types: `w:CT_MarkupRange/`, `b:CT_NameType/`, `b:CT_NameOrCorporateType/`.
- **Bookmark**, `w:bookmarkStart`, `w:bookmarkEnd`: `w:id`, `w:name` (at most 40 characters), `w:colFirst`, `w:colLast` (a block of table columns), `w:displacedByCustomXml` `next`, `prev`. Word opens no file with too many. Missing start or end: to measure.
- **Contents**, `TOC` (2.1% of documents): `\a` captions without label, `\b` bookmark, `\c` caption name, `\d` separator, `\f` type of `TC` entries, `\h` links, `\l` levels of `TC`, `\n` no page numbers (all or a range), `\o` heading levels, `\p` separator between entry and number (one character), `\s` chapter number from a counter, `\t` styles and levels, `\u` outline levels, `\w` keep tabs, `\x` keep line breaks, `\z` hide numbers in web view.
- **Entry for contents**, `TC` text `\f` `\l` `\n`.
- **References**: `REF` (or the bookmark's name alone) `\d` `\f` `\h` `\n` `\p` `\r` `\t` `\w`; `PAGEREF` `\h` `\p`; `NOTEREF` and old `FTNREF` `\f` `\h` `\p`; `STYLEREF` `\l` `\n` `\p` `\r` `\t` `\w` (style name or number 1 to 9).
- **Caption numbers**, `SEQ` name, bookmark, `\c` repeat, `\h` hide, `\n` next, `\r` reset to, `\s` reset at heading level (0.8%).
- **Index**, `INDEX`: `\b` bookmark, `\c` columns 1 to 4, `\d` separator of counter and page, `\e` between entry and number, `\f` type, `\g` in ranges, `\h` heading letters, `\k` before cross-references, `\l` between numbers, `\o` Chinese order, `\p` letters, `\r` run in, `\s` counter, `\y` readings, `\z` language. Entry `XE` text with levels by `:`, up to 7 (the dialog makes 2), `\b` `\f` `\i` `\r` `\t` `\y`.
- **Table of authorities**, `TOA` `\b` `\c` `\d` `\e` `\f` `\g` `\h` `\l` `\p` (five or more pages become "passim") `\s`; entry `TA` `\b` `\c` `\i` `\l` `\r` `\s`. Categories are kept by Word, 16.
- **Other documents**, `RD` path `\f`.
- **Citation and bibliography**, `CITATION` tag `\f` `\l` `\m` `\n` `\p` `\s` `\t` `\v` `\y`; `BIBLIOGRAPHY` `\f` `\l` `\m`. Content controls `w:citation`, `w:bibliography` mark them ([60](60-forms-content-controls.md)).
- **Sources**, `b:Sources` (`SelectedStyle`, `StyleName`, `URI`), each `b:Source`:
  - `b:SourceType`: `ArticleInAPeriodical`, `Book`, `BookSection`, `JournalArticle`, `ConferenceProceedings`, `Report`, `SoundRecording`, `Performance`, `Art`, `DocumentFromInternetSite`, `InternetSite`, `Film`, `Interview`, `Patent`, `ElectronicSource`, `Case`, `Misc`.
  - Persons, `b:Author` with `b:Artist`, `b:BookAuthor`, `b:Compiler`, `b:Composer`, `b:Conductor`, `b:Counsel`, `b:Director`, `b:Editor`, `b:Interviewee`, `b:Interviewer`, `b:Inventor`, `b:ProducerName`, `b:Translator`, `b:Writer`, `b:Author`, `b:Performer`; each a `b:NameList` of `b:Person` (`b:Last`, `b:First`, `b:Middle`) or `b:Corporate`.
  - Facts, text up to 255 characters: `b:AbbreviatedCaseNumber`, `b:AlbumTitle`, `b:BookTitle`, `b:Broadcaster`, `b:BroadcastTitle`, `b:CaseNumber`, `b:ChapterNumber`, `b:City`, `b:Comments`, `b:ConferenceName`, `b:CountryRegion`, `b:Court`, `b:Day`, `b:DayAccessed`, `b:Department`, `b:Distributor`, `b:Edition`, `b:Guid`, `b:Institution`, `b:InternetSiteTitle`, `b:Issue`, `b:JournalName`, `b:LCID`, `b:Medium`, `b:Month`, `b:MonthAccessed`, `b:NumberVolumes`, `b:Pages`, `b:PatentNumber`, `b:PeriodicalTitle`, `b:ProductionCompany`, `b:PublicationTitle`, `b:Publisher`, `b:RecordingNumber`, `b:RefOrder`, `b:Reporter`, `b:ShortTitle`, `b:StandardNumber`, `b:StateProvince`, `b:Station`, `b:Tag`, `b:Theater`, `b:ThesisType`, `b:Title`, `b:Type`, `b:URL`, `b:Version`, `b:Volume`, `b:Year`, `b:YearAccessed`.
- Dialogs: Table of Contents, Table of Figures, Table of Authorities, Index (type, columns, language, right-align numbers, leader), Caption (label, position, chapter number, separator), Cross-reference (Page number, Paragraph number, no context, full context, Above/below, text, caption parts).

## Not in the file
- Word prints the saved result; `PAGEREF`, `STYLEREF`, `SEQ`, `REF` may be worked out again at printing.
- Look of entries: styles TOC 1 to 9, Table of Figures, Index 1 to 9, Index Heading, Table of Authorities, TOA Heading, Caption, Bibliography; the right tab and dots come from these or from direct settings.
- Word's own paragraph formats for citation styles (APA, MLA and others, transformation files outside the document).
- Words "above", "below", "on page" in the language of Word and text; error texts.
- Sorting of an index by language.
- Which heading `STYLEREF` finds: on the page first, then backwards, then forwards; in headers the first or last on the page.

## Where it can be set
Anywhere; `TOC` and `INDEX` usually are whole paragraphs, the index in a continuous section with its own columns.

## Works together with
- [58](58-page-numbers-dates-fields.md) switches, update, page format. 27 paragraph numbers in `\n`, `\r`, `\w`. 25 outline level `w:outlineLvl`. 19 tabs and leader. [42](42-columns.md) index columns. [41](41-headers-footers.md) running heads. [47](47-notes.md) references to notes. [60](60-forms-content-controls.md) contents control and placeholders. [61](61-tracked-changes-comments.md) deleted headings. 14 hidden headings, `_Toc` bookmarks. 11, 25 link style on entries. 66 equations in headings. [35](35-tables-across-pages.md), [40](40-sections-breaks.md).
- Document settings for new captions (`w:captions`) come from Word's template and don't change a finished file.
- Also 09, 26, 55, 63, 64, 71, 72, 74, as their entries say.

## Extremes
- Empty result; result of 1 line and of 20 pages; entries longer than the line; numbers wider than the tab; tab stop beyond the margin; entry with picture, equation, line break.
- Bookmark around a table, part of a cell, columns, a note, a deleted text; empty bookmark; two with one name; missing one; crossing ends; 40 and 41 characters.
- `STYLEREF` with no match, in a header over ten pages, in notes, for a text style; numbers with no list.
- `SEQ` restarted, hidden, in text boxes and tables (order of counting), 0 and negative.

## Questions for step 2
1. Which of these fields does Word work out again when printing, and where?
2. In which order does `SEQ` count through body, tables, text boxes, notes, headers?
3. Which paragraph does `STYLEREF` take in header, footer, body, note, each with `\l`, and on a page that starts inside a paragraph of the style?
4. What do `\n`, `\r`, `\w`, `\t`, `\d` print for several list levels?
5. What does `\p` print on the same page, and in which language?
6. What prints for a missing bookmark or note, in each code?
7. When `PAGEREF` is worked out, in which number format and with which chapter part?
8. Does the saved contents table keep its look, including tabs, when nothing is updated?
9. Does a bookmark's presence ever change layout?
10. Are citations printed from saved text only?
11. Do zero-width entries (`XE`, `TC`, `TA`) take place, break a word, or hold a line open?
12. How is an index laid out in columns, and what is balanced?
13. Which marks does `w:displacedByCustomXml` shift?
14. When contents are updated: which formatting of a heading goes along, from its style and set by hand?
