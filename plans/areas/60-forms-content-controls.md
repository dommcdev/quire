# 60. Form fields and content controls
Old form fields, content controls, custom XML around text, ActiveX controls, and the document protection that goes with forms. Other fields are [58](58-page-numbers-dates-fields.md); ActiveX pictures 69.

## Settings
Shared types: `w:CT_String/`, `w:CT_String255/`, `w:CT_DecimalNumber/`, `w:CT_SdtDocPart/`, `w14:CT_OnOff/`, `w14:CT_SdtCheckboxSymbol/` (attributes `w:val`; `w14:val` `true`, `false`, `1`, `0`; `w14:font`).

**Form fields** (3.8%): codes `FORMTEXT`, `FORMCHECKBOX`, `FORMDROPDOWN`, settings in `w:ffData` (missing: not a valid field) or as old data in `w:fldData`:
- `w:name` (Word allows 20 letters in its dialog), `w:enabled`, `w:calcOnExit`.
- **Text**, `w:textInput`: `w:type` `regular`, `number`, `date`, `currentTime`, `currentDate`, `calculated`; `w:default` up to 255; `w:maxLength` 1 to 32767; `w:format` up to 64 (Uppercase, Lowercase, First capital, Title case; number and date pictures). An empty field holds five wide spaces.
- **Check box**, `w:checkBox`: `w:sizeAuto` or `w:size` in half points, `w:default`, `w:checked`: on, off.
- **List**, `w:ddList`: up to 25 `w:listEntry` (255 characters), `w:default` 0 to 24, `w:result`.
- Dialog also: help and status text, macros (not printed).

**Content controls**, `w:sdt` (4.1%), around text in a line, paragraphs, rows, cells, in ruby; `w:sdtPr`, `w:sdtEndPr`, `w:sdtContent`:
- **Kind**: `w:richText`, `w:text` (`w:multiLine`), `w:comboBox`, `w:dropDownList` (`w:lastValue`; `w:listItem` `w:displayText`, `w:value`), `w:date`, `w:picture`, `w14:checkbox`, `w:docPartObj`, `w:docPartList`, `w:group`, `w:equation`, `w:citation`, `w:bibliography`, `w15:repeatingSection` (`w15:sectionTitle`, allow insert and delete), `w15:repeatingSectionItem`, `w14:entityPicker`. None: rich text.
- **Date**: `w:fullDate`, `w:dateFormat`, `w:lid`, `w:storeMappedDataAs` `text`, `date`, `dateTime`, `w:calendar` `gregorian`, `hijri`, `umalqura`, `hebrew`, `taiwan`, `japan`, `thai`, `korea`, `saka`, `gregorianXlitEnglish`, `gregorianXlitFrench`, `gregorianUs`, `gregorianMeFrench`, `gregorianArabic`, `none`.
- **Check box**: `w14:checked`, `w14:checkedState`, `w14:uncheckedState` with font and character.
- **Building block**: `w:docPartGallery`, `w:docPartCategory`, `w:docPartUnique`.
- **Empty**: `w:placeholder` with `w:docPart` (text kept in `w:glossaryDocument`), `w:showingPlcHdr` on, off.
- **Linked data**, `w:dataBinding` and `w15:dataBinding`: `w:xpath`, `w:prefixMappings`, `w:storeItemID`; data parts `ds:datastoreItem` `ds:itemID`; cover page data `cppr:CoverPageProperties`: `cppr:PublishDate`, `cppr:Abstract`, `cppr:CompanyAddress`, `cppr:CompanyPhone`, `cppr:CompanyFax`, `cppr:CompanyEmail`, and the properties of [58](58-page-numbers-dates-fields.md), even `ap:ScaleCrop`, `ap:LinksUpToDate`, `ap:SharedDoc`, `ap:HyperlinksChanged`. `w:dataBinding` turns rich text into plain text in Word; `w15:dataBinding` on rich text stores a whole formatted document as text in the data. `storeItemChecksum` of Word 2020 is a checksum of the data part, missing from our list of items.
- **Look on screen**, `w15:appearance` `boundingBox`, `tags`, `hidden`; `w15:color` (`w:val`, `w:themeColor`, `w:themeTint`, `w:themeShade`).
- **Names and locks**: `w:alias`, `w:tag`, `w:id`, `w:temporary`, `w:lock` `sdtLocked`, `contentLocked`, `unlocked`, `sdtContentLocked`.
- **Text look**: `w:rPr` in `w:sdtPr`: for new text; to check for saved text. `w:rPr` in `w:sdtEndPr`: for the mark at the control's end.

**Custom XML around text**, `w:customXml`, `w:customXmlPr`, `w:attr` (`w:uri`, `w:name`, `w:val`), own `w:placeholder`. Range marks beside it may carry `w:displacedByCustomXml` `next`, `prev`. Word drops it on opening since 2010, keeping the text. To check: the same for smart tags.

**Placeholders and blocks**: `w:docParts`, `w:docPart`, `w:docPartPr`, `w:name` (`w:decorated`), `w:gallery`, `w:docPartBody`. Galleries: `placeholder`, `any`, `default`, `docParts`, `coverPg`, `eq`, `ftrs`, `hdrs`, `pgNum`, `tbls`, `watermarks`, `autoTxt`, `txtBox`, `pgNumT`, `pgNumB`, `pgNumMargins`, `tblOfContents`, `bib`, `custQuickParts`, `custCoverPg`, `custEq`, `custFtrs`, `custHdrs`, `custPgNum`, `custTbls`, `custWatermarks`, `custAutoTxt`, `custTxtBox`, `custPgNumT`, `custPgNumB`, `custPgNumMargins`, `custTblOfContents`, `custBib`, `custom1`, `custom2`, `custom3`, `custom4`, `custom5`.

**ActiveX**, `w:control` (`w:name`, `w:shapeid`, `r:id`) with `ax:ocx` (`ax:classid`, `ax:license`, `ax:persistence` `persistPropertyBag`, `persistStream`, `persistStreamInit`, `persistStorage`), `ax:ocxPr` (`ax:name`, `ax:value`), `ax:font`, `ax:picture`.

**Whole document**
- `w:documentProtection` `w:edit` `none`, `readOnly`, `comments`, `trackedChanges`, `forms`; `w:enforcement`. `w:formProt` in a section: off = free text there.
- **Print only the form's data**, `w:printFormsData`: on, off: the rest stays blank.
- **On screen**: `w:formsDesign`, `w:doNotShadeFormData`, `w:alwaysShowPlaceholderText`, `w:showXMLTags`, `w:doNotDemarcateInvalidXml`.

## Not in the file
- Does Word, when opening, replace the saved text by the linked data, by the placeholder, by the chosen list entry?
- Size and drawing of the old check box: a box with a cross, by font size or `w:size`.
- Word's option "print form data only" and "print XML tags"; grey field shading isn't printed.
- Width of an empty text field; whether its wide spaces may break or hang.
- The current date and time in `currentDate` and `currentTime`.

## Where it can be set
Around almost any content, also headers and notes. Look of placeholders: style "Placeholder Text".

## Works together with
- [58](58-page-numbers-dates-fields.md) fields inside controls, calculated fields; [59](59-contents-references-captions-indexes.md); 15 breaks at and in check boxes; 20 line height; 5, 14 fonts of check marks; [28](28-table-widths.md), [31](31-merged-cells.md) controls around rows and cells; 48 picture control; 66 equation control; [61](61-tracked-changes-comments.md); 21, 23 paragraphs at the edge of a control; 69 ActiveX pictures; 14 hidden text; 27 lists in controls.
- 35 controls around rows that split. 40 `w:formProt` of a section. 64 Hijri and Hebrew calendars, controls in right-to-left text. Also 41, 70, 71, 74, as their entries say.

## Extremes
- Control with no content, with an empty paragraph, nested 5 deep, around a whole table, one row, one cell, half a sentence, a page break, a section end.
- Placeholder shown but text different; link to a missing part, missing node, several lines, markup characters; linked text with line ends in a one-line control.
- Check box size 1, 2, 20, 3276 half points, in text of other size; raised; checked and default different; list with no entry, `w:result` past the end.
- Form field without `separate`, with a multi-paragraph result; maximum length shorter than the text.

## Questions for step 2
1. For each kind of control: does Word print the saved content or new content from link, list, date or placeholder?
2. Which wins when linked data and saved text differ, and in which look does new text appear? Also for formatted text, with paragraphs and tables, and when the checksum doesn't fit?
3. Is placeholder text printed, and in which colour?
4. How is the old check box drawn: size, place, thickness, width in the line, for each size setting?
5. Which text prints for an old list with no saved result?
6. Are `currentDate`, `currentTime` and `calculated` worked out before printing?
7. Do a control's edges change line breaks, spacing between paragraphs, or kerning?
8. What does `w:printFormsData` leave out: text, lines, tables, pictures; and is its place kept?
9. Does any kind of protection change paper: form fields, sections with `w:formProt` off, the brackets of areas others may edit?
10. Does a control around cells or rows change widths or borders?
11. What is printed for an ActiveX control: saved picture or drawn anew?
12. Does text in dropped custom XML and smart tags print as if they weren't there, with their own placeholder?
13. Does an empty form field's width come from its wide spaces, in which font?
14. Does `w14:checked` or the saved character decide the mark?
15. Do the settings called "on screen" change print: `w:showXMLTags`, `w:alwaysShowPlaceholderText`, `w:formsDesign`, `w:doNotShadeFormData`, `w15:appearance`, `w15:color`?
16. Which document properties can a control show, and how does it write numbers, dates and yes or no?
17. Does the formatting in `w:sdtEndPr` change the line's height, an empty control or the text behind it?
18. Does a picture control linked to data show the saved picture or the one in the data?
