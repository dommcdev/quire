# 74. Word's own options for printing and viewing
Settings of Word, Windows and the printer that change the page though the file stays the same. Each option is either **fixed**, part of the [reference environment](../../docs/reference-environment.md), or **varied** in step 2, because readers use it and Quire should offer the same.

## Settings
**Varied: what is printed** (reference Word's state in brackets)
- Word Options > Display: Print drawings created in Word (on), Print background colors and images (off), Print document properties (off), Print hidden text (off), Update fields before printing (off), Update linked data before printing (off).
- Advanced > Print: Use draft quality (off), Print pages in reverse order (off), Print XML tags (off), Print field codes instead of their values (off), Allow fields containing tracked changes to update before printing (on), Scale content for A4 or 8.5 × 11" paper sizes (on), Print PostScript over text (off), front or back of the sheet for duplex printing (off). For this document only: Print only the data from a form (off; `w:printFormsData`), Print PostScript over text (`w:printPostScriptOverText`, which Microsoft says Word ignores).
- Print page: what (All Pages, Selection, Current Page, Custom; Document Info, List of Markup, Styles, AutoText Entries, Key Assignments), Print Markup (on), only odd or even pages, both sides, collated, 1, 2, 4, 6, 8 or 16 pages on a sheet, Scale to Paper Size, paper, margins.
- Review: markup shown (Simple, All, None, Original), kinds and people, balloons and their looks ([61](61-tracked-changes-comments.md)).

**Varied: export to PDF**, `ExportAsFixedFormat`; the reference uses every default
- Optimise for print (default) or screen; pages; document or document with markup; document properties; bookmarks (none, headings, Word's own); structure tags; text as pictures where a font can't be embedded; PDF/A (ISO 19005-1). In the dialog: Standard, Minimum size, password.
- Against printing to a PDF printer, which is another way through Word.

**Varied: saved in the file, but only a view or an order to Word**
- `w:view` `w:val`: `none`, `print`, `outline`, `masterPages`, `normal`, `web`. `w:displayBackgroundShape` ([43](43-page-borders-background.md)). `w:updateFields` ([58](58-page-numbers-dates-fields.md)). `w:revisionView` ([61](61-tracked-changes-comments.md)).

**Fixed: layout**
- Advanced: Use Advanced Typography, Use Smart Justification, Use Hyphenation (all on); Optimize character positioning for layout rather than readability (off). What "Use Advanced Typography" and "Use Smart Justification" do was never measured, so each is switched once to learn it.
- Use draft font in Draft and Outline views (off); Show text wrapped within the document window (off); Expand all headings when opening a document (off); Show white space between pages (on); Show field codes (off); Show picture placeholders (off); Show pixels for HTML features (off).
- Display: hidden text, paragraph marks and other signs shown (off). Shown hidden text takes room on screen: does it on paper?
- Use Normal style for bulleted or numbered lists (off), and the layout options, which belong to the document ([3](03-layout-options.md)).

**Fixed: pictures and fonts**
- Image Size and Quality: Discard editing data (off), Do not compress images in file (off), Default resolution 220 ppi (or High fidelity, 330, 150, 96): only on saving? Font substitution table: default. Embed fonts (off).

**Fixed: links and safety**
- Update automatic links at open (on), Confirm file format conversion on open (off), Protected View, macros, blocked file types, trusted places.

**Fixed: language**
- Word's language English (US): words Word writes itself ("Table of Contents", "Error! …", "Page 1 of 2"), the template's paper (Letter), names of built-in styles.
- Editing languages English (US) only: no East Asian or right-to-left options in the dialogs. Turning one on adds them, and Microsoft says it may change defaults and some layout options.
- Proofing tools installed: English (US), French, Spanish. Automatic hyphenation needs the tool of the text's language ([16](16-hyphenation.md)).
- Windows: region and its separators, date and paper, character set for programs without Unicode, clock and time zone, theme colours and contrast (`sysClr`, [72](72-colours.md)), display scale.

**Fixed: printer and person**
- Printer Microsoft Print to PDF, 600 dpi, Letter, colour; its trays, smallest margins and fonts. Word lays text out for it ([1](01-units-and-rounding.md)).
- User name, initials, address (fields); Normal template; add-ins (none).

**Only on screen**, no effect on paper expected: Never change the document page color, dark page, highlighter marks, zoom, rulers, text boundaries, crop marks, bookmarks, object anchors, field shading, draft view, Web Layout, Read Mode, subpixel positioning.

## Not in the file
Everything here except the four settings saved in the file. Kept in the registry, in Normal.dotm, in Windows or in the printer's settings.

## Where it can be set
File > Options (Display, Advanced, Language, Save, Trust Center), File > Print, Export and Save As, Review, the View tab, the printer's properties, Windows' settings; by policies and by macros (`Options`, `ActiveWindow.View`, `PrintOut`, `ExportAsFixedFormat`).

## Works together with
- 1 dots of the printer. 4, 5 fonts of printer and screen, text as pictures. 10, 15, 17 typography options. 16 installed tools. 63, 64 editing languages.
- 14 hidden text printed. 39 scaling, pages on a sheet, odd pages. 41 headers on single pages. 43 background. 47 notes in hidden text. 49, 53, 55, 57 drawings switched off.
- 52 resolution of pictures in draft and in small PDFs. 54 effects and transparency in PDF/A. 58, 59 updating, field codes, error words. 60 only a form's data. 61 markup. 66 equations as text in PDF. 69 controls and links. 71 links and included files. 72 colour printers, black and white.

## Extremes
- A page longer with hidden text, field codes or new field results than without; the page count changing while printing.
- A4 document on Letter and back, with a page border at the edge, with mixed sizes.
- 16 pages on a sheet of mixed directions. Selection of half a line, one cell, one shape.
- Markup of 50 people with balloons in a landscape section.
- Printer with other dots (203, 300, 1200), with wide unprintable edges, without colour, or none at all.
- PDF/A of a document with transparency, a font that may not be embedded, with a password.

## Questions for step 2
1. Does export to PDF follow each print option, or only printing? Which reference PDFs depend on one?
2. Do pages, lines and places stay the same between export and printing to the PDF printer?
3. What changes on the page when hidden text, field codes, XML tags or document properties are printed?
4. Is a hidden paragraph laid out the same when it's shown on screen during export?
5. What is left of a page with drawings switched off: pictures, text boxes, room for wrapping?
6. How is the background printed, and does the option need `w:displayBackgroundShape`?
7. How does Word scale for A4 and Letter, for other paper, and for several pages on a sheet: factor, place, rounding?
8. Which fields get new results on opening, exporting and printing, with each update option?
9. What do "Use Advanced Typography", "Use Smart Justification" and "Optimize character positioning" change in lines and letters?
10. Do PDF options (screen, PDF/A, tags, text as pictures) move, redraw or recolour anything?
11. What changes with another printer: resolution, paper, no printer?
12. What changes when another editing or display language is on?
13. Does `w:view` change an exported page?
14. What does draft quality leave out?
15. Which options kept in Word override what the file says, and which does the file override?
16. How are only a form's data printed: at the same places, in which look?
