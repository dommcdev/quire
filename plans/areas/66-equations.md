# 66. Equations
Office maths (`m:oMath`, `m:oMathPara`): every structure, its letters, spaces, lines and breaks. The `EQ` field belongs to fields (area 58), old Equation Editor objects to [69](69-embedded-objects.md), `equationxml` pictures for older versions to 57.

Documents: 1.1% inline, 0.6% on a line of their own.

## Settings
**On or off:** `m:val` of each switch: true, false, on, off, 0, 1; a switch without `m:val` is on.

**Document**, `m:mathPr`
- `m:mathFont` (at most 31 letters; Word uses it only for new equations). `m:smallFrac`, `m:dispDef` (off: margins, alignment and wrap settings are ignored), `m:lMargin`, `m:rMargin`, `m:defJc`, `m:wrapIndent` (absent = 1440 twips), `m:wrapRight`, `m:intLim`, `m:naryLim`, `m:brkBin` (before, after, repeat), `m:brkBinSub` (--, -+, +-). `m:preSp`, `m:postSp`, `m:interSp`, `m:intraSp`: Word drops them.

**Equation:** `m:oMathPara` > `m:oMathParaPr` > `m:jc` (left, right, center, centerGroup); several `m:oMath` with line breaks between. Inline `m:oMath`.

**Run**, `m:r`
- `m:rPr`: `m:lit`, `m:nor` (ordinary text), `m:scr` (roman, script, fraktur, double-struck, sans-serif, monospace), `m:sty` (p, b, i, bi; absent = italic), `m:brk` `m:alnAt` (`m:val` the older name), `m:aln`. `m:t` (spaces always kept).
- `w:rPr` inside it: font, size, colour, shading, `w14:` effects; bold and italic there are moved to `m:sty`. `w:oMath` marks an empty equation's paragraph mark.
- `m:ctrlPr`: look of the structure's own signs (fraction bar, root, brackets), with `w:ins`, `w:del`, `w:moveFrom`, `w:moveTo` (`w:CT_MathCtrlMove/`: `w:author`, `w:date`, `w16du:dateUtc`, `w:id`).

**Structures** (arguments `m:e`, `m:num`, `m:den`, `m:fName`, `m:lim`, `m:sub`, `m:sup`, `m:deg`; each may hold `m:argPr` `m:argSz` −2 to 2)
- Accent `m:acc`: `m:accPr` > `m:chr` (absent U+0302; any accent, or none).
- Bar `m:bar`: `m:barPr` > `m:pos` (top, bot; absent = bot).
- Box `m:box`: `m:boxPr` > `m:opEmu`, `m:noBreak` (on in Word, off in the standard; ignored with `m:opEmu`), `m:diff`, `m:brk`, `m:aln`.
- Bordered box `m:borderBox`: `m:borderBoxPr` > `m:hideTop`, `m:hideBot`, `m:hideLeft`, `m:hideRight`, `m:strikeH`, `m:strikeV`, `m:strikeBLTR`, `m:strikeTLBR`.
- Brackets `m:d`: `m:dPr` > `m:begChr` "(", `m:sepChr` "|", `m:endChr` ")" (any sign, or empty), `m:grow` (on), `m:shp` (centered, match).
- Equation array `m:eqArr`: `m:eqArrPr` > `m:baseJc` (top, center, bottom, bot), `m:maxDist`, `m:objDist`, `m:rSpRule` (0 single, 1 one and a half, 2 double, 3 exact, 4 multiple), `m:rSp`. At most 64 rows. Alignment by `&` in `m:t`.
- Fraction `m:f`: `m:fPr` > `m:type` (bar, skw, lin, noBar).
- Function `m:func`: `m:funcPr`.
- Sign above or below `m:groupChr`: `m:groupChrPr` > `m:chr` (absent U+23DF), `m:pos`, `m:vertJc`.
- Limits `m:limLow`, `m:limUpp`: `m:limLowPr`, `m:limUppPr`.
- Matrix `m:m`: `m:mPr` > `m:baseJc`, `m:plcHide`, `m:rSpRule`, `m:rSp`, `m:cGpRule` (0 to 4, in the same order), `m:cGp`, `m:cSp` (to 31680), `m:mcs` > `m:mc` > `m:mcPr` > `m:count` (1 to 64), `m:mcJc` (left, center, right); `m:mr`.
- Large operators `m:nary`: `m:naryPr` > `m:chr` (absent U+222B), `m:limLoc` (undOvr, subSup), `m:grow`, `m:subHide`, `m:supHide`.
- Phantom `m:phant`: `m:phantPr` > `m:show`, `m:zeroWid`, `m:zeroAsc`, `m:zeroDesc`, `m:transp`.
- Root `m:rad`: `m:radPr` > `m:degHide`.
- Scripts `m:sPre` (`m:sPrePr`), `m:sSub` (`m:sSubPr`), `m:sSubSup` (`m:sSubSupPr` > `m:alnScr`), `m:sSup` (`m:sSupPr`).
- In drawings and charts: `a14:m`. Long text kept in `equationxml`.

## Not in the file
- The font's own numbers: the `MATH` table (constants such as axis height, script scale, gaps; italic correction; accent places; corner kerning; larger forms; parts for building signs), and its `ssty` and `rtlm` (mirrored) forms. Other maths fonts than Cambria Math, and fonts without a table.
- Letter mapping: script and style to the mathematical letters; digits, Greek, dotless i and j, letters that have none.
- Classes of signs (operator, relation, punctuation, opening, closing, ordinary, large) and the space for every pair, in every size.
- Sizes: display, text, script, script of script, cramped; lowest size; rounding to half points.
- Growing signs: which form, when built from parts, overlap, rounding to dots.
- Breaking long equations: where, how deep inside brackets, what's repeated, place of the next lines.
- Automatic shortening of lines, kerning, spaces typed by hand (U+2009, U+200A, U+2003 …), invisible signs (U+2061 to U+2064).
- Line height of inline and display equations; first baseline at the top of the page.
- Places of digits in the PDF: letters or outlines; bars as rectangles; rounding.

## Where it can be set
Run, control properties, equation, document. Equation Options dialog: default font, inline small size for nested fractions, integral and n-ary limits, break before or after or duplicate, minus handling, left and right margins, justification (left, right, centred, centred as group), indent of wrapped line or right align; equation numbers by `#`; copying as MathML or linear text and automatic building only matter while editing. Ribbon: professional, linear, normal text, change to inline.

## Works together with
- Paragraph alignment, indents, tabs, direction (17, 18, 19, 64); spacing before and after (21), line spacing (20), line grid (45).
- Run size, raised text (8), colour, highlight, underline (11), hidden text (14), tracked changes (61): changed arguments, deleted structures.
- Cells (28, 30: width of a cell with an equation), text boxes, columns, notes, headers; page breaks inside a long equation (23).
- Line breaks by hand (15), wrapping around objects (50).
- East Asian and right-to-left text inside (63, 64); fields, bookmarks and notes inside equations.
- Modes (2); SmartArt and charts hold `a14:m` or only a picture as fallback.
- 13 text effects on equations. 57 the picture for older versions. 67 equations kept in chart text. 68 equations in SmartArt text. Also 04, 05, 58, 59, 60, 72, 73, 74, as their entries say.

## Extremes
- Every argument empty (placeholder box: printed or not?), one letter, tall, deep, many levels.
- Brackets of 1 to 20 lines; empty bracket; same sign both sides; unusual signs; separators with three parts.
- Root of a tall fraction, with long degree; accent over several letters, over i, over a tall thing.
- Matrix 1×1, 64×64, with gaps in it, different heights; equation array with many `&`.
- Hidden degree or limit that isn't empty: Word shows it in an unexpected place.
- Display equation next to text in the same paragraph becomes inline; two next to each other are merged.
- Width 0 phantom; `m:argSz` at its ends; run sizes that differ in one structure; 1 pt and 200 pt.
- Equation wider than the line without any operator; wider than a cell.
- Ordinary text in an equation with its own font; emoji; Arabic digits; Chinese.
- Exact line height lower than the equation; text raised around it.

## Questions for step 2
1. Which font numbers does Word use for each structure, and how does it round them to dots?
2. What size has each argument, at each depth, inline and on its own line; with `m:argSz` and `m:smallFrac`?
3. Which space stands between each pair of sign classes, in each size? What class has each sign of Unicode?
4. Which letter is drawn for every `m:scr`, `m:sty`, `m:nor`, `m:lit`?
5. Where do numerator, bar and denominator go, for every `m:type`, and how wide is the bar?
6. Where do scripts go, with italic correction, corner kerning, tall bases, primes, before and behind?
7. Which form and size have brackets, for each height, `m:shp`, `m:grow` and sign? How are built ones assembled?
8. The same for roots, bars, braces, accents and arrows.
9. Where do limits go, for `m:limLoc`, `m:intLim`, `m:naryLim`, inline and display, and how large is the operator?
10. What widths, gaps and baselines do matrices and equation arrays have, for each rule?
11. How does `m:maxDist`, `m:objDist`, `&` and `m:aln` spread space?
12. What does each setting of the box (`m:opEmu`, `m:noBreak`, `m:diff`, `m:brk`, `m:aln`) change in spacing and breaks?
13. Where does an equation break, inline and on its own line, in which order of preference, and where do next lines start?
14. Where does a display equation stand for each `m:jc`, with indents, margins, `m:dispDef`, several equations, and numbers by `#`, also when equation and number don't fit side by side?
15. Which line height and baseline does an equation give, inline and display, with every line spacing and with the grid?
16. What does a font without `MATH` table, or a missing one, give?
17. How are placeholders, hidden limits and empty arguments printed?
18. How are colour, highlight, underline, strike, tracked changes and text effects drawn on structures?
19. How are spaces and invisible signs treated, and where does automatic spacing end at normal text?
20. Is display style changed in cells, text boxes, notes, or next to text?
21. Do right-to-left paragraphs or Arabic text change an equation's direction? Are roots, integrals, brackets and scripts mirrored, and with the font's `rtlm` forms?
22. What do `m:brkBin`, `m:brkBinSub`, `m:brk`, `m:wrapIndent` and `m:wrapRight` change at a break?
23. How thick and how far from its contents is the line of a bordered box, with each side hidden and each strike?
24. How wide and high is a phantom, for each of its settings?
