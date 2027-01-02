# 18. Indents, question 1: which indent wins?

## The rule

There are three slots: the **start side**, the **end side**, and the **first
line**. In left-to-right text the start side is the left and the end side is
the right. The first-line slot is signed: `w:firstLine` is a positive offset
of the first line from the start indent, `w:hanging` is the same offset
negated.

Each slot keeps two fields, one in twips and one in characters, and each
field is settled level by level, from the document defaults through the
styles the paragraph's style is based on and the paragraph's style to the
paragraph itself. The highest level that sets a field wins that field,
whatever name it uses; the three slots are independent. Within one level,
when both names for a field stand in the same `w:ind`, `w:start` beats
`w:left`, `w:end` beats `w:right`, and `w:hanging` beats `w:firstLine`
(even `w:hanging="0"`); attribute order in the XML does not matter. If a
paragraph's properties hold two `w:ind` elements, the last one wins. The
Normal style counts as a level in the chain; indents in character, linked
character and table styles do not apply to a paragraph.

The character field, when non-zero, is the indent, whatever the twips field
says and at whatever level each was set: a style's `w:leftChars` beats the
paragraph's own `w:left`, and a style's `w:left` is beaten by the
paragraph's `w:leftChars`. Zero is a real setting. A character zero in the
defaults or a style clears both fields below it. A character zero in the
paragraph's own `w:ind` clears only the character field and leaves the
twips field standing — and a character attribute with no twips attribute
beside it had set that twips field to its own raw number, so style
`w:leftChars="200"` with direct `w:leftChars="0"` indents 200 twips
(10 pt), not nothing, while the same zero in a style over the defaults
indents nothing. A twips zero likewise wins its field, but does not clear
a character field set below it.

Negative values are ordinary: a negative start indent moves every line left
of the margin, a negative `w:hanging` indents the first line, and so on.
Nothing is clamped at zero, at the margin, or at the opposite indent.
Values are read as signed 16-bit integers, so 40000 stands for −25536 and
−40000 for 25536; the negation for `w:hanging`/`w:hangingChars` happens
after that wrapping, so `w:hanging="32768"` and `w:hanging="-32768"` both
put the first line far left of the margin.

The `*Chars` attributes (`w:leftChars`, `w:startChars`, `w:rightChars`,
`w:endChars`, `w:firstLineChars`, `w:hangingChars`) are in hundredths of a
character, and one character is the **document defaults' font size**,
whatever size the runs, the paragraph mark or the style say: with defaults
at 18 pt and runs at 12 pt, `w:leftChars="200"` indents 36 pt. The font
itself does not matter, in the five fonts tried.

A hanging indent also moves the start indent, in two ways. Hanging in
characters grows the start indent's character field by the hanging amount,
so `w:hangingChars="200"` alone puts later lines 24 pt in (at 12 pt) and
the first line at the margin, and `w:left="1440" w:firstLineChars="-100"`
puts later lines 12 pt in — the grown character field beats the twips
start indent. Hanging in twips grows a start indent given in characters by
the hanging amount, but does not grow a twips or unset start indent:
`w:hanging="1440"` alone puts the first line 72 pt left of the margin and
later lines at the margin.

Each settled indent is rounded to a whole printer dot (1/600 inch,
0.12 pt, halves rounding up) before lines are placed; the first line's
whole indent is rounded as one number, not part by part. Line widths are
likewise whole dots, rounding up from about 0.47 of a dot rather than
half (measured on right-aligned lines whose width fell just below the
half-dot). A centred line's start is put on the dot grid, halves
rounding down. Hanging growth that brings the start character field
exactly to zero clears the start indent altogether, twips field too. When the start and end indents leave less room than a
word needs on every line, Word breaks between letters, one letter to a
line; a first-line indent alone that leaves no room only wraps words, and
a first line that does have room is not letter-broken even when later
lines are. Text placed wholly off the page is not printed.

Modes 15, 14, 12, 11 and none written, the five fonts (Calibri, Arial,
Times New Roman, Cambria, Verdana), Letter and A4, and left-, right-,
centre- and justified paragraphs all behaved the same in these examples.
Spacing variants (before/after, auto multiple, atLeast, exact) moved the
baselines as the predictor has them: an auto multiple spreads the lines
without moving the first baseline, atLeast pushes the first baseline down
by the extra line height, and exact puts the baseline at 0.8 of the line
height. Baseline place otherwise varies a dot by font and size in a way no
single pair of ratios fits, so the predictor carries measured ascent and
line-height ratios per font and size.

## Evidence

571 example documents, each with a left-aligned paragraph (markers on the
first and second lines) and a right-aligned paragraph, printed in Word and
measured with `muse.sh read`. They cover: each of the six twips attributes
alone at 16 values from −40000 to 40000; pairs on one level; the same
attribute at defaults/base/style/direct; different names for one slot at
different levels; each `*Chars` attribute alone; twips against characters
on one level and across levels; character-field precedence pairs and
zero-cancelling at each level; negative character indents against twips
and character start indents; wrapping at ±32767, ±32768 and beyond;
dot-rounding at 1–21 twips and small character values; baselines at
9–20 pt in five fonts; the character size when defaults, style, paragraph
mark and runs disagree; character, linked and table styles and the Normal
style; attribute order; two `w:ind` elements; spacing and alignment
variants; and a subset across modes, fonts, paper and sizes. The predictor
`question-1.py` gets all 571 right to half a dot, 2183 of 2183 values.
An earlier version missed six (huge `w:firstLineChars` baselines, two
right-aligned widths just below the half-dot, and the centred line);
targeted documents for those cases (100 right/centred lines of varying
text in five fonts, and baselines after up to 30 lines) pinned the
width-rounding, centring and Calibri 12 line-height rules above. Of
those 138 targeted documents 136 are right; the two misses are the
baseline after exactly 20 Calibri 12 lines, 0.09 pt high.

60 further documents with random indents at random levels (defaults, base,
style, direct; twips and characters mixed, including zeros) were printed
the same way; the predictor gets all 60 right, 240 of 240 values. A
second fresh set of 60 random documents, this time also mixing
left/centre/justified alignment and A4, is likewise all right,
240 of 240 values; it is what showed the hanging-growth-to-zero rule
and the 18 pt Arial/Cambria baselines.

Examples of the field rule: `w:left="720" w:start="1440"` indents 72 pt;
style `w:start="1440"` with direct `w:left="720"` indents 36 pt; style
`w:leftChars="200"` with direct `w:left="720"` indents 24 pt at 12 pt;
style `w:leftChars="200"` with direct `w:leftChars="0"` indents 10 pt;
`w:firstLine="720" w:hanging="0"` has no first-line offset;
`w:leftChars="300" w:firstLineChars="-100"` puts later lines 48 pt in and
the first line 36 pt in.

## Not tested yet

- The character size when the document defaults set no size; fonts and
  sizes beyond the five fonts at 9–20 pt; baseline place at other sizes.
- A direct character zero with no character value below it. Marker
  places part-way along a line (after other text) are not covered; the
  examples all put markers at a line's start.
- Right-to-left paragraphs, mirrored indents, tabs, numbering, indents
  inside table cells, columns, frames and objects are outside this
  question's frame.
