# 25. Styles, defaults and themes
How the settings of a run or paragraph are found. What each setting does is in its own area. Table styles' own rules are 34, list styles [27](27-numbering.md).

## Settings
- **Styles** `w:styles`, `w:style`: `w:type` `paragraph`, `character`, `table`, `numbering`; `w:styleId`; `w:default` (the standard: the last one of a type counts if there are several); `w:customStyle`. Inside: `w:name` (built-in names mean something to Word: `heading 1` to `9`, `List Paragraph`, `Hyperlink`, `footnote reference`), `w:aliases`, `w:basedOn`, `w:link`, `w:pPr`, `w:rPr`. Names up to 253 characters, no commas.
- **Use of a style** `w:pStyle`, `w:rStyle`.
- **Second copy of the styles** `stylesWithEffects`, a part that only Word 2010 writes.
- **Defaults** `w:docDefaults` with `w:rPrDefault`, `w:pPrDefault`.
- **Theme:** fonts `w:asciiTheme`, `w:hAnsiTheme`, `w:eastAsiaTheme`, `w:cstheme` = `majorAscii`, `majorHAnsi`, `majorEastAsia`, `majorBidi`, `minorAscii`, `minorHAnsi`, `minorEastAsia`, `minorBidi`; languages `w:themeFontLang` `w:val`, `w:eastAsia`, `w:bidi`. Colours `w:themeColor` (`dark1`, `light1`, `dark2`, `light2`, `text1`, `background1`, `text2`, `background2`, `accent1`, `accent2`, `accent3`, `accent4`, `accent5`, `accent6`, `hyperlink`, `followedHyperlink`, `none`), `w:themeTint`, `w:themeShade`, mapped by `w:clrSchemeMapping` (`w:bg1`, `w:t1`, `w:bg2`, `w:t2`, accents, links).
- **The theme part** `a:theme` with `a:themeElements`, or `a:themeOverride` for a chart:
  - `a:fontScheme`: `a:majorFont`, `a:minorFont`, each with `a:latin`, `a:ea`, `a:cs` and `a:font` with `script` and `typeface` for single scripts; chosen by `major`, `minor`, `none`
  - `a:clrScheme`: `a:dk1`, `a:lt1`, `a:dk2`, `a:lt2`, `a:accent1` to `a:accent6`, `a:hlink`, `a:folHlink`, each fixed (`a:srgbClr`) or Windows' own (`a:sysClr` with `val` and `lastClr`): `scrollBar`, `background`, `activeCaption`, `inactiveCaption`, `menu`, `window`, `windowFrame`, `menuText`, `windowText`, `captionText`, `activeBorder`, `inactiveBorder`, `appWorkspace`, `highlight`, `highlightText`, `btnFace`, `btnShadow`, `grayText`, `btnText`, `inactiveCaptionText`, `btnHighlight`, `3dDkShadow`, `3dLight`, `infoText`, `infoBk`, `hotLight`, `gradientActiveCaption`, `gradientInactiveCaption`, `menuHighlight`, `menuBar`
  - shapes and charts name them by `a:schemeClr`: `dk1`, `lt1`, `dk2`, `lt2`, `tx1`, `tx2`, `bg1`, `bg2`, `accent1` to `accent6`, `hlink`, `folHlink`, `phClr`, and can map them anew with `clrMap`, `overrideClrMapping`, `clrMapOvr`
  - `a:fmtScheme` with `a:fillStyleLst`, `a:lnStyleLst`, `a:effectStyleLst` (`a:effectStyle`), `a:bgFillStyleLst`, and `a:objectDefaults` with `a:spDef`, `a:lnDef`, `a:txDef`: looks of shapes, 53 and 54
- **Outline level** `w:outlineLvl` 0 to 9: no effect of its own, but contents lists use it; Microsoft: ignored in Heading 1 to 9.
- **Template** `w:attachedTemplate` with `w:linkStyles`: styles are replaced by the template's on opening (1 of 613 files).
- **Imported parts** `w:altChunk` with `w:altChunkPr`, `w:matchSrc`: keep the source's look.
- **Built-in styles the file doesn't define**, `w:latentStyles` `w:count` with `w:lsdException` `w:name`: a list for the program, unless a paragraph names one of them.
- Theme and styles of the glossary part are separate.

## Not in the file
- **Order:** defaults, table style, paragraph style, numbering, character style, direct; Microsoft: numbering comes after the paragraph style.
- **Toggles** `w:b`, `w:i`, `w:bCs`, `w:iCs`, `w:caps`, `w:smallCaps`, `w:strike`, `w:dstrike`, `w:outline`, `w:shadow`, `w:emboss`, `w:imprint`, `w:vanish`: levels cancel each other; Microsoft's notes differ from the standard in four points, for defaults, paragraph and table styles and by version.
- What is joined (tabs, borders by side, `w:ind`, `w:spacing`, `w:rFonts` by attribute) and what is replaced whole (`w:shd`, `w:lang`?).
- Missing things: no styles part, no defaults, no default style, no Normal, unknown `w:styleId`, one of another type, a circle of `w:basedOn`, doubled ids, no theme. Word's built-in definitions step in for some: for instance a file without defaults gets Aptos, 12 pt and 1.15 spacing in earlier notes.
- Limits: 4,079 styles, 253 characters; ids compared with or without case.
- Styles with the id `NoList`, `DefaultParagraphFont`, `TableNormal`: content ignored.
- The reader's own Normal.dotm: does it ever matter?
- A linked pair: paragraph style used on words.
- "Automatically update document styles", and updates on opening in the reference environment.

## Where it can be set
Here it's about all levels: defaults, table style and its conditions, paragraph style and what it's based on, numbering style and level, character style, direct, paragraph mark `w:rPr`.
Dialogs: Create New Style (types paragraph, character, linked, table, list; based on, following, add to gallery, automatically update, only in this document), Manage Styles > Set Defaults (font, size, colour, position, spacing) and Design > Paragraph Spacing (Default, No Paragraph Space, Compact, Tight, Open, Relaxed, Double, Custom), which write the document defaults; Design > Themes, Style Set, Colors, Fonts, Effects.

## Works together with
Every setting of text and paragraphs. Table styles' special rules on size and alignment (34, `w:compatSetting`), numbering's indent (18, 27), links' style and contents lists (58, 59), notes' styles (47), tracked changes (61: old settings), field results.

Also 21, 32, 33, 43, 44, 51, 52, 53, 67, 68, as their entries say.

## Extremes
Chain of 1, 11, 50 and 4,000 styles; a circle; every toggle at five levels; defaults with everything set; empty `w:rPr`; a style with a `w:numPr` whose level names another style; Normal renamed; Heading 1 with another id or in another language; the same property twice; settings in a place where the standard forbids them.

## Questions for step 2
1. Exact order of levels for each setting, with a table style and numbering in play?
2. Which settings join by attribute and which are replaced whole? One test for each attribute of each element.
3. Toggles: result for every combination of levels, in each mode?
4. What does Word use when something is missing, doubled or damaged: styles part, `w:docDefaults`, default style, style id, theme, language?
5. Which built-in names bring behaviour or formatting that the file doesn't state?
6. How do `w:rStyle` with a paragraph style's id (`w:link` or not), `w:pStyle` with a character style's id, doubled ids and circles behave?
7. Does a style's name or id decide, with which case?
8. When do `w:themeColor` and RGB, or theme font and name, conflict, and who wins across levels?
9. Which values come from Windows through `sysClr`?
10. Does `w:linkStyles` change a file opened read-only without its template?
11. Which formatting does the paragraph mark pass to labels, empty lines and notes?
12. Does a paragraph that names a built-in style the file doesn't define, listed in `w:latentStyles` or not, get Word's own version of it?
13. Does Word ever read the `stylesWithEffects` part, when it disagrees with the styles?
