# 58. Page numbers, dates and other fields
Every field whose printed text Word may work out: page and section numbers, dates, document information, sums, mail merge, barcodes, moving and overprinting. Contents, references, captions, indexes, citations are [59](59-contents-references-captions-indexes.md); form fields [60](60-forms-content-controls.md); Office equations 66; automatic paragraph numbers 27.

## Settings
Shared types: `w:CT_String/`, `w:CT_DecimalNumber/`, `w:CT_UnsignedDecimalNumber/` (all `w:val`).

**How a field is written**
- **Short form**, `w:fldSimple`: `w:instr`, `w:fldLock`, `w:dirty`.
- **Long form**, `w:fldChar` `w:fldCharType` `begin`, `separate`, `end`; `w:fldLock` (never update), `w:dirty` (update on opening): on, off. The code stands in `w:instrText` (deleted: `w:delInstrText`), with `xml:space` `default` or `preserve`; private data in `w:fldData`. Fields may nest and span paragraphs. Microsoft: at most 10 formatting switches and 10 others per field; space needed between name and arguments; the field name itself can't come from a nested field; a picture switch must come first.
- **Link around fields**, `w:hyperlink` `r:id` `w:anchor` `w:docLocation` `w:tgtFrame` `w:tooltip` `w:history`.
- **Old page number mark**, `w:pgNum`, and old date marks `w:dayShort`, `w:dayLong`, `w:monthShort`, `w:monthLong`, `w:yearShort`, `w:yearLong`.
- **Update all on opening**, `w:updateFields`: on, off (asks first).
- **Decimal sign**, `w:decimalSymbol`. The list separator comes from the system.

**Page numbering of a section**, `w:pgNumType`
- `w:fmt`: any of the `w:ST_NumberFormat` names, listed and explained in [47](47-notes.md) (0.3% not decimal). Absent: `decimal`.
- `w:start` (10%): 0 to 4294967295. Absent: goes on.
- `w:chapStyle` 0 to 255, heading level 1 to 9: puts the chapter number before the page number. `w:chapSep`: `hyphen`, `period`, `colon`, `emDash`, `enDash`; absent: hyphen.

**Formats common to all fields**
- **Number picture**, `\#`: `0`, `#`, `x`, `.`, `,`, `-`, `+`, other characters, `'text'`, `` `caption name` ``, up to three parts divided by `;` (positive; negative; zero). Separators from the system.
- **Date picture**, `\@`: `d`, `dd`, `ddd`, `dddd`, `M`, `MM`, `MMM`, `MMMM`, `yy`, `yyyy`, `h`, `hh`, `H`, `HH`, `m`, `mm`, `s`, `ss`, `am/pm`, `AM/PM`, `'text'`; East Asian and other calendars: `aaa`, `A`, `bb`, `bbbb`, `BB`, `BBBB`, `D`, `DD`, `DDD`, `DDDD`, `e`, `ee`, `E`, `EE`, `g`, `gg`, `ggg`, `G`, `GG`, `n`, `nn`, `O`, `w`, `W`, `y`, `Y`, `YY`, `YYYY`; Thai `ว` to `วววว`, `ด` to `ดดดด`, `ปป`, `ปปปป`. The names follow the language of the field code.
- **General**, `\*`:
  - Numbers: `Arabic`, `ArabicDash`, `ALPHABETIC`, `alphabetic`, `ROMAN`, `roman`, `Ordinal`, `OrdText`, `CardText`, `DollarText`, `Hex`, `AIUEO`, `IROHA`, `ARABICABJAD`, `ARABICALPHA`, `BAHTTEXT`, `CHINESENUM1` to `CHINESENUM3`, `CHOSUNG`, `GANADA`, `CIRCLENUM`, `DBCHAR`, `SBCHAR`, `DBNUM1` to `DBNUM4`, `GB1` to `GB4`, `HEBREW1`, `HEBREW2`, `HINDIARABIC`, `HINDICARDTEXT`, `HINDILETTER1`, `HINDILETTER2`, `KANJINUM1` to `KANJINUM3`, `THAIARABIC`, `THAICARDTEXT`, `THAILETTER`, `VIETCARDTEXT`, `ZODIAC1` to `ZODIAC3`.
  - Text: `Caps`, `FirstCap`, `Lower`, `Upper`.
  - Look of the result: `CHARFORMAT` (like the first letter of the code), `MERGEFORMAT` (keep the old result's look), `MERGEFORMATINET` (keep the picture's size).
- **Calendar**, `\h` Hijri or Hebrew, `\s` Saka, `\u` Um-al-Qura; `\l` last used format.

**Field codes of this area** (not case-sensitive)
- Numbering: `PAGE` (29.5% of documents), `NUMPAGES` (7.1%), `SECTION`, `SECTIONPAGES`; `REVNUM`, `EDITTIME`.
- Date and time: `DATE`, `TIME`, `CREATEDATE`, `SAVEDATE`, `PRINTDATE`: `\@`, `\h` (Hijri), `\s` (Saka), `\u` (Um-al-Qura), `\l`.
- Document information: `AUTHOR`, `COMMENTS`, `DOCPROPERTY` name, `DOCVARIABLE` name, `FILENAME` `\p`, `FILESIZE` `\k` `\m`, `INFO` category, `KEYWORDS`, `LASTSAVEDBY`, `NUMCHARS`, `NUMWORDS`, `SUBJECT`, `TEMPLATE` `\p`, `TITLE`, `USERADDRESS`, `USERINITIALS`, `USERNAME`.
- Sums, `=`: operators `+ - * / ^ %` and comparisons `= < > <= >= <>`; `ABS`, `AND`, `AVERAGE`, `COUNT`, `DEFINED`, `FALSE`, `INT`, `MAX`, `MIN`, `MOD`, `NOT`, `OR`, `PRODUCT`, `ROUND`, `SIGN`, `SUM`, `TRUE`, also `IF`; cells `A1`, `A1:B2`, `B:B`, `1:1`, `R1C1`, `ABOVE`, `BELOW`, `LEFT`, `RIGHT`, another table through its bookmark.
- Choice and questions: `IF`, `COMPARE` (with `*` and `?`), `SET`, `ASK` `\d` `\o`, `FILLIN` `\d` `\o`, `QUOTE`.
- Mail merge: `MERGEFIELD` `\b` `\f` `\m` `\v`, `MERGEREC`, `MERGESEQ`, `NEXT`, `NEXTIF`, `SKIPIF`, `DATABASE` `\b` `\c` `\d` `\f` `\h` `\l` `\o` `\s` `\t`, `ADDRESSBLOCK` `\c` `\d` `\e` `\f` `\l`, `GREETINGLINE` `\e` `\f` `\l`.
- Text from elsewhere: `INCLUDETEXT` and `INCLUDE` ([71](71-imported-content.md)), `INCLUDEPICTURE` `\c` `\d` `\x` `\y` (1.1%; the same), `IMPORT`, `LINK` `\a` `\b` `\d` `\f` `\h` `\p` `\r` `\t` `\u`, `DDE`, `DDEAUTO`, `EMBED`, `SHAPE`, `AUTOTEXT`, `GLOSSARY`, `AUTOTEXTLIST` `\s` `\t`.
- Letters and position: `SYMBOL` `\a` `\f` `\h` `\j` `\s` `\u`; `ADVANCE` `\d` `\l` `\r` `\u` `\x` `\y`; `EQ` with `\a` (`\ac \al \ar \co \hs \vs`), `\b` (`\bc \lc \rc`), `\d` (`\ba \fo \li`), `\f`, `\i` (`\fc \in \pr \su \vc`), `\l`, `\o` (`\ac \al \ar`, and `\ad` with `\* jc0` and up, `\* "Font:…"`, `\* hps…`, which old phonetic guides use, 63), `\r`, `\s` (`\ai \di \do \up`), `\x` (`\bo \le \ri \to`).
- Numbers of paragraphs: `LISTNUM` `\l` `\s`; old: `AUTONUM` `\s`, `AUTONUMLGL` `\e` `\s`, `AUTONUMOUT`, `BIDIOUTLINE`.
- Barcodes: `DISPLAYBARCODE`, `MERGEBARCODE` (plus `\a`) with data and a type (`QR`, `CODE128`, `CODE39`, `JPPOST`, `EAN8`, `EAN13`, `JAN8`, `JAN13`, `UPCA`, `UPCE`, `NW7`, `ITF14`, `CASE`) and `\h` height in twips, `\s` scale 10 to 1000%, `\q` error level, `\p` `STD` `SUP2` `SUP5` `CASE`, `\x`, `\d`, `\c` `STD` `EXT` `ADD`, `\r` turn 0 to 3, `\f` and `\b` colours, `\t` text; `BARCODE` `\b` `\f` `\u`.
- Buttons: `MACROBUTTON`, `GOTOBUTTON`. Links: `HYPERLINK` `\h` `\l` `\m` `\n` `\o` `\s` `\t`. Hidden: `PRIVATE`, `ADDIN`, `DATA`, `HTMLCONTROL`. Printer: `PRINT` `\p`. `CONTROL` is [60](60-forms-content-controls.md).

**Where field values come from**
- **Application properties**, `ap:Properties`: `ap:Template`, `ap:Manager`, `ap:Company`, `ap:HyperlinkBase`, `ap:Application`, `ap:AppVersion`, `ap:Pages`, `ap:Words`, `ap:Characters`, `ap:CharactersWithSpaces`, `ap:Lines`, `ap:Paragraphs`, `ap:TotalTime`, `ap:DocSecurity`; from presentations `ap:Slides`, `ap:Notes`, `ap:HiddenSlides`, `ap:MMClips`, `ap:PresentationFormat` (to check whether `DOCPROPERTY` can show them). Core properties (title, subject, creator, keywords, description, last modified by, revision, category, status, dates) are a part of their own.
- **Custom properties**, `op:Properties`, `op:property` (`fmtid`, `pid`, `name`, `linkTarget`) with a value of type `vt:variant`, `vt:blob`, `vt:oblob`, `vt:stream`, `vt:ostream`, `vt:storage`, `vt:ostorage`, `vt:empty`, `vt:null`, `vt:i1`, `vt:i2`, `vt:i4`, `vt:int`, `vt:i8`, `vt:ui1`, `vt:ui2`, `vt:ui4`, `vt:uint`, `vt:ui8`, `vt:r4`, `vt:r8`, `vt:decimal`, `vt:lpstr`, `vt:lpwstr`, `vt:bstr`, `vt:date`, `vt:filetime`, `vt:bool`, `vt:cy`, `vt:error`, `vt:vstream`, `vt:clsid`, `vt:cf` (`vt:vstream` has a `version`); `vt:vector` (`size`, `baseType`), `vt:array` (`lBound`, `uBound`, `baseType`). Base types: `variant`, `i1`, `i2`, `i4`, `i8`, `ui1`, `ui2`, `ui4`, `ui8`, `r4`, `r8`, `lpstr`, `lpwstr`, `bstr`, `date`, `filetime`, `bool`, `cy`, `error`, `clsid`, `cf`, `int`, `uint`, `decimal`. Long ones: `lp:LongProperties`, `lp:LongProp` `name`.
- **Variables**, `w:docVars`, `w:docVar` `w:name`, `w:val`. **Template**, `w:attachedTemplate`. **Statistics without subdocuments**, `w:doNotIncludeSubdocsInStats`.
- **Mail merge**, `w:mailMerge`: `w:mainDocumentType` (`catalog`, `envelopes`, `mailingLabels`, `formLetters`, `email`, `fax`), `w:dataType` (`textFile`, `database`, `spreadsheet`, `query`, `odbc`, `native`), `w:linkToQuery`, `w:connectString`, `w:query`, `w:dataSource`, `w:headerSource`, `w:doNotSuppressBlankLines`, `w:viewMergedData` (shows a record's data instead of the field names), `w:activeRecord`, and `w:odso`: `w:udl`, `w:table`, `w:src`, `w:colDelim`, `w:fHdr`, `w:type` (`database`, `addressBook`, `document1`, `document2`, `text`, `email`, `native`, `legacy`, `master`), `w:fieldMapData` (`w:type` `null` or `dbColumn`, `w:name`, `w:mappedName`, `w:column`, `w:lid`, `w:dynamicAddress`). Records: `w:recipients`, `w:recipientData` (`w:active`, `w:column`, `w:uniqueTag`), and `wne:recipients`, `wne:recipientData` (`wne:active`, `wne:hash`).
- **Building blocks** for `AUTOTEXT` and `GLOSSARY`, `w:glossaryDocument`, `w:docParts`, `w:docPart`, `w:docPartPr`: `w:name` (`w:decorated`), `w:style`, `w:category`, `w:gallery`, `w:types` (`w:all`) with `w:type` (`none`, `normal`, `autoExp`, `toolbar`, `speller`, `formFld`, `bbPlcHdr`), `w:behaviors` with `w:behavior` `content`, `p`, `pg`; text in `w:docPartBody`. Gallery: `placeholder`, `any`, `default`, `docParts`, `coverPg`, `eq`, `ftrs`, `hdrs`, `pgNum`, `tbls`, `watermarks`, `autoTxt`, `txtBox`, `pgNumT`, `pgNumB`, `pgNumMargins`, `tblOfContents`, `bib`, `custQuickParts`, `custCoverPg`, `custEq`, `custFtrs`, `custHdrs`, `custPgNum`, `custTbls`, `custWatermarks`, `custAutoTxt`, `custTxtBox`, `custPgNumT`, `custPgNumB`, `custPgNumMargins`, `custTblOfContents`, `custBib`, `custom1`, `custom2`, `custom3`, `custom4`, `custom5`.
- **Calendars** (names shared with [60](60-forms-content-controls.md)): `gregorian`, `hijri`, `umalqura`, `hebrew`, `taiwan`, `japan`, `thai`, `korea`, `saka`, `gregorianXlitEnglish`, `gregorianXlitFrench`, `gregorianUs`, `gregorianMeFrench`, `gregorianArabic`, `none`.

## Not in the file
- **When Word updates**: on opening, on laying out pages, before printing, or only by hand, different per field. Else the saved result prints. This is the main question of the area.
- The option "update fields before printing", "print field codes instead of their values", "update linked data before printing", "field codes showing".
- The clock, time zone, user name, initials and address, file name and place, system language with its separators, printer. `DATE` and `TIME` in reference prints are those of that day.
- Error texts such as "Error! Bookmark not defined." in Word's own language, and the bold type they have.
- Grey shading of fields is only on screen.

## Where it can be set
Anywhere in text, also in headers, notes, text boxes, cells, links, list text (not), content controls. Look: from the runs of the saved result, or from the switches above.
Word's Field dialog offers 73 names. It leaves out the barcodes `DISPLAYBARCODE` and `MERGEBARCODE`, `GLOSSARY`, `IMPORT`, `INCLUDE`, `EMBED`, `SHAPE`, `DDE`, `ADDIN` and others, which work when typed or come from older files.

## Works together with
- [39](39-paper-margins.md), [40](40-sections-breaks.md) restarts and blank pages. [41](41-headers-footers.md) values for each page. [35](35-tables-across-pages.md) repeated headers. [47](47-notes.md) formats. 27 chapter numbers, `LISTNUM`, number formats. 66 equations beside `EQ`. 8, 20 `ADVANCE`, raised text. 48, 52, 69 included pictures and linked objects. 49, 57 `SHAPE`. 15 result text breaks like other text. 64 digits in right-to-left text. [61](61-tracked-changes-comments.md) changed fields. [60](60-forms-content-controls.md). 5, 14 `SYMBOL` fonts.
- 3: `convMailMergeEsc`, `uiCompat97To2003`, `displayHangulFixedWidth`.
- 28 a result that widens a column; 29 a result of another height; 23 results that add a line or page. 63 East Asian numbers, calendars and phonetic guides in fields. Also 09, 11, 19, 25, 55, 59, 70, as their entries say.

## Extremes
- Field with no result; no `separate`; no `end`; no code; 10 levels deep; begun in one paragraph, cell or note and ended in another; unknown code; misspelt switch; code split over many runs; locked and dirty at once.
- Long result replacing a short one so that a line or page changes; page count that changes itself.
- `PAGE` in body, header, note, text box, anchored object, over a page end; page 0, 4294967295; each format at large numbers.
- Dates before 1900, no date, 31 February in a picture; `yyy`; quoted text with no end.
- Sums over empty and text cells, merged cells, negative in brackets, division by zero, currency signs, two numbers in one cell.
- `NUMPAGES` with restarted numbers, with blank pages. Merge fields with no source.

## Questions for step 2
1. For each field code: does Word print the saved result or a new one, in the reference setup, in body, header, note and text box?
2. Does `w:dirty`, `w:fldLock` or `w:updateFields` change that?
3. What prints when the saved result is missing?
4. Which look does a new result get with no switch, `CHARFORMAT`, `MERGEFORMAT`? The last one also when the new result has more or fewer words than the old?
5. What do `PAGE`, `SECTION`, `SECTIONPAGES`, `NUMPAGES` show on blank pages, shared pages, restarted sections, in repeated header rows and in text boxes?
6. What does `NUMPAGES` do with a first page numbered 0 (Microsoft describes one less)?
7. Does `ArabicDash` or a section's format carry over to `NUMPAGES`, `PAGEREF`, `SECTIONPAGES`?
8. Which heading gives the chapter number on a page with none, and in which format?
9. What does each date item print, per language, and for unknown items?
10. What is the exact output of each `\*` format at 0, negatives, fractions and large values, and is it the same as in lists ([27](27-numbering.md), question 1)?
11. How do `w:pgNum` and the old date marks print, and in which format?
12. Exactly how does `ADVANCE` move text, and does it change line height, breaks, and the next lines?
13. How does `EQ` draw each part (`\f`, `\r`, `\i`, `\b`, `\a`, `\x`, `\o`, `\s`, `\d`): letter size, line thickness, gaps, baseline?
14. How are barcodes drawn in the PDF: size, quiet space, font of the text, errors?
15. Does `MACROBUTTON` text print as ordinary text, and can it break over lines?
16. What prints for merge fields with no data source, and for `w:viewMergedData`?
17. Which fields does Word ignore inside others, and what prints then?
18. Is included or linked text, and a linked picture, taken from the file or loaded again?
19. Which properties part wins if title or author stand in several places?
20. Which fields print nothing but still take a place in the line (hidden marks, `PRIVATE`, `SET`, `ASK`)?
21. What does each `\#` number picture give, with every sign, part and separator?
22. How do the calendars and `\h`, `\s`, `\l` change a date?
23. How does `=` work out a sum: order, rounding, cell references, empty and merged cells, and which error texts does it print?
24. What do `IF`, `COMPARE`, `SET`, `ASK`, `FILLIN` and `QUOTE` print, with which look?
25. Which numbers do `LISTNUM`, `AUTONUM`, `AUTONUMLGL`, `AUTONUMOUT` and `BIDIOUTLINE` print, do they count with the lists, and where does the text after them stand?
26. Does `SYMBOL` print like `w:sym`, and what do its `\h` and `\s` do to the line?
27. How is each type of custom property, and a variable, written out?
28. When a page count changes the number of pages, how often does Word lay out again, and what stays?
29. Is a saved result with several sizes, spaces, tabs, paragraphs, a table or a picture laid out as if it stood there without the field?
30. Does `PRINT` draw anything in the PDF?
31. Do `w:hyperlink` and the field `HYPERLINK` print alike, whatever and wherever they point, and does the link add a visible frame in the PDF?
