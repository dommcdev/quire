# 48. Inline pictures
Pictures and other objects standing in a line of text like a letter: their size, their room on the line and the line's height. Not here: crop, turn and colour ([51](51-crop-rotate-recolour.md)), the pixels ([52](52-picture-formats.md)), floating objects ([49](49-floating-position.md)).

Documents: 27.6% have an inline picture, 1.1% an inline group, 0.9% an inline shape, 0.2% an inline chart.

## Settings
**DrawingML** (`w:drawing` > `wp:inline` > `a:graphic` > `a:graphicData` > `pic:pic`)
- Size on the line, `wp:extent` `cx` `cy`: EMU, 0 to 2147483647 in Word.
- Size of the picture itself, `a:xfrm` > `a:ext` `cx` `cy` in `pic:spPr`: may differ from `wp:extent`, or be absent.
- Room for effects, `wp:effectExtent` `l` `t` `r` `b`: EMU, may be negative; absent = 0. Added to the size (MS-OI29500).
- Distance from text, `wp:inline` `distT` `distB` `distL` `distR`: EMU, absent = 0. Written by Word for inline objects although the dialog greys them out.
- Kind of object, `a:graphicData` `uri`: picture, chart, chartex, diagram, lockedCanvas, wordprocessingShape, wordprocessingGroup, wordprocessingCanvas, ink, 3-D model, table, or one Word doesn't know.
- Picture data, `a:blip` `r:embed`, `r:link`, `cstate` (see 52). Both, one, neither, or a broken link.
- `pic:blipFill` `rotWithShape`; `pic:nvPicPr`, `pic:cNvPr`, `wp:docPr`: `id` (0 or above 2147483646: Word doesn't open the file), `hidden` (true, false).
- An `mc:AlternateContent` around it: Word takes the first `mc:Choice` it understands, else `mc:Fallback`.

**VML** (`w:pict` or `w:object` > `v:shape`, `v:rect`, `v:image` …, `v:imagedata`)
- `style`: `width`, `height` in pt, in, cm, mm, pc, px or EMU; without a unit pixels in the standard, and in a group the group's own units; `position:static` or none means inline; `mso-position-horizontal-relative:char` with `mso-position-vertical-relative:line` is how Word writes an inline group or canvas. Percent, em, ex and `auto` are not supported.
- Own size for objects: `w:dxaOrig`, `w:dyaOrig` in twips (69).
- Border around an inline picture: `w10:bordertop`, `w10:borderleft`, `w10:borderbottom`, `w10:borderright` (type `w10:CT_Border/`) with `type`, `width` (eighths of a point), `shadow`, and the colours `o:bordertopcolor`, `o:borderleftcolor`, `o:borderbottomcolor`, `o:borderrightcolor`. Types: none, single, thick, double, hairline, dot, dash, dotDash, dashDotDot, triple, thinThickSmall, thickThinSmall, thickBetweenThinSmall, thinThick, thickThin, thickBetweenThin, thinThickLarge, thickThinLarge, thickBetweenThinLarge, wave, doubleWave, dashedSmall, dashDotStroked, threeDEmboss, threeDEngrave, HTMLOutset, HTMLInset.
- `w10:anchorlock`: Word writes it on inline groups, canvases and some objects.
- The horizontal rule (`o:hr`) is in [57](57-vml-wordart-watermarks.md).

**Run and paragraph around it** (`w:rPr`): `w:position` (raised or lowered picture), `w:vertAlign`, `w:sz` and font of the picture's run, `w:bdr`, `w:shd`, `w:highlight`, `w:u`, `w:strike`, `w:vanish`, `w:spacing`, `w:w`, `w:kern`, `w:rtl`.

## Not in the file
- Rounding of EMU to twips and to printer dots, separately for the drawing, the room on the line and the line's height.
- What the run's font adds to the height of a line that holds only a picture, with and without a paragraph mark of another size.
- Whether a picture wider than the text area is shrunk, runs over the edge, or is cut. Word shrinks at insertion only, and the file holds the result.
- Breaking: a line may break before and after a picture as it may around some letters. Which ones, and with no-break space or a word joiner?
- Spaces after a picture at the end of a line, and justified lines with pictures.
- Missing, damaged or blocked pictures: the red cross or an empty frame, its size and its text.
- PDF number format: digits and rounding of the picture's matrix; clip path around it.

## Where it can be set
Directly, or as old VML. Table cells, text boxes, headers, footers, footnotes, endnotes, comments, fields (`INCLUDEPICTURE`, `SHAPE`, `EMBED`), hyperlinks, content controls (picture control), list bullets (`w:numPicBullet`, area 26), ruby text, equations (Word may fail to open `w:pict` in one).

## Works together with
- Line spacing (20): exact height cuts the picture or lets it overlap; multiple spacing scales only the text part; "at least". Line grid (45) rounds the line up.
- Alignment (17), indents (18), tabs (19: a picture after a centre, right or decimal tab), line breaks (15).
- Superscript and raised text (8), letter spacing (10), borders and shading of text (12), highlight and underline (11).
- Turned or cropped pictures (51): which box takes the room. Shadows, glow, outline (54, 53): `wp:effectExtent` is only Word's saved guess.
- Cells: automatic column widths (28) take a picture as an unbreakable word, exact row height (29) cuts it, turned text (38) turns it.
- Text boxes (55): cut at the sides. Columns (42): cut or not at the next column. Keep together and page ends (23): a picture taller than the page.
- Tracked changes (61): an inserted or deleted picture, and its outline in the margin view.
- Compatibility modes (2): the height rule changed in 15. Layout options (3).
- 64 pictures in right-to-left lines. Also 07, 14, 35, 41, 47, 52, 56, 57, 58, 60, 67, 68, 69, 70, 71, as their entries say.

## Extremes
- Size 0 in one or both directions, 1 EMU, just under and over a whole twip and a half dot, larger than 22 in, over 32767 and 65535 twips.
- `wp:extent` against `a:ext`: different aspect, one of them 0, `a:xfrm` absent.
- `wp:effectExtent` negative, larger than the picture, or only on one side.
- Two pictures side by side, with and without space; a picture alone, first, last; only pictures on a line; several heights.
- A picture as the only thing in a paragraph with exact, multiple below 1, and "at least" spacing; with space before at the top of a page.
- Taller than the rest of the page, than a page, than a cell with exact height, than a header (pushes the body down), than the footnote area.
- Right-to-left paragraph; turned page text; a frame; the last paragraph of a cell; in a hidden run; in a field that's collapsed.
- Inline chart, SmartArt, ink, group, canvas and text box: same room as a picture?
- DrawingML with a VML fallback of another size; only VML; both unreadable. Modes 15, 14, 12, 11 and none.

## Questions for step 2
1. For each way to write a size (DrawingML, VML, object, `.doc`), how do size on the page, room on the line and height of the line round?
2. Does `a:ext` or `wp:extent` decide when they differ, and how is the picture fitted?
3. Do `distT`, `distB`, `distL`, `distR` of `wp:inline` ever show?
4. Where do `wp:effectExtent` values, and the shadows of old shapes, count: width, height above, height below, place? Negative ones too?
5. What height does a line get from picture, text, run font and paragraph mark, for every spacing rule and mode?
6. How much of a picture shows in a line of exact height, and over what does it lie?
7. Where may a line break next to a picture, and what happens to spaces there?
8. What does a picture wider or higher than its room do in the body, a column, a cell, a text box, a header and a note? Which of them cut it, and where exactly?
9. How do `w:position`, `w:vertAlign`, run borders, shading, highlight and underline treat a picture? Does a link around it underline it?
10. How are `w10:` and run borders around a picture drawn: inside or outside its size, and do they take room?
11. What is printed for a missing, damaged, blocked or unknown picture, in which size, with which text?
12. Do inline charts, groups, canvases, text boxes, ink, objects and 3-D models take the same room and line height as a picture of the same `wp:extent` and `wp:effectExtent`, for every spacing rule?
13. Which copy does Word take ([02](02-compatibility-modes.md), question 5), and when is `a:graphicData` with an unknown `uri` skipped?
14. Does a hidden picture (`hidden`, `w:vanish`) keep any room?
15. How does a picture count in a justified line, after each kind of tab, and in character-grid lines?
16. Does `w10:anchorlock` change where an old shape stands?
