# 18. Indents, question 1: which indent wins?

## The rule

There are three slots: the **start side**, the **end side**, and the **first
line**. In left-to-right text the start side is the left and the end side is
the right.

Each slot is settled level by level, from the document defaults through the
style the paragraph's style is based on and the paragraph's style to the
paragraph itself. The highest level that says anything about a slot wins that
slot, whatever name it uses; lower levels then say nothing about that slot,
even under the other name. The three slots are independent: a direct
`w:left` does not disturb a style's `w:hanging`, and so on. Zero is a real
setting: it wins over a lower level's value.

Within one level, when both names for a slot stand in the same `w:ind`:

- `w:start` beats `w:left`;
- `w:end` beats `w:right`;
- `w:hanging` beats `w:firstLine`, even `w:hanging="0"`, which cancels a
  `w:firstLine` beside it.

The first-line slot is signed: `w:firstLine` is a positive offset of the
first line from the start indent, `w:hanging` is the same offset negated.
Negative values are ordinary: a negative start indent moves every line left
of the margin, a negative `w:hanging` indents the first line, and so on.
Nothing is clamped at zero, at the margin, or at the opposite indent.
Values are read as signed 16-bit integers, so 40000 stands for −25536 and
−40000 for 25536.

The `*Chars` attributes (`w:leftChars`, `w:startChars`, `w:rightChars`,
`w:endChars`, `w:firstLineChars`, `w:hangingChars`, in hundredths of a
character) form the same three slots, with the same within-level order
(`startChars` over `leftChars`, and so on). A non-zero character value, at
**any** level, beats every twips value for that slot, at any level: a
style's `w:leftChars` beats the paragraph's own `w:left`. A character value
of zero cancels character values below it and lets the twips value through.
One character is the paragraph's font size: `w:leftChars="200"` at 12 pt is
24 pt, at 10 pt is 20 pt, at 18 pt is 36 pt, in every font and mode tried.

One asymmetry: a hanging indent given in characters also moves the start
indent. `w:hangingChars="200"` alone puts later lines 24 pt in (at 12 pt)
and the first line at the margin, as if the start indent had grown by the
hanging amount. A negative `w:firstLineChars` does the same. A hanging
indent in twips does not: `w:hanging="1440"` alone puts the first line
72 pt left of the margin and later lines at the margin.

Each settled indent is rounded to a whole printer dot (1/600 inch,
0.12 pt) before lines are placed: `w:left="1"` and `w:left="-1"` both put
the line at the margin. Line widths are likewise whole dots. When the
start and end indents leave less room than a word needs on every line, Word
breaks between letters, one letter to a line; a first-line indent alone
that leaves no room only wraps words. Text placed wholly off the page is
not printed.

Modes 15, 14, 12, 11 and none written, the five fonts (Calibri, Arial,
Times New Roman, Cambria, Verdana), Letter and A4, left- and right-aligned
paragraphs all behaved the same in these examples.

## Evidence

396 example documents, each with a left-aligned paragraph (markers on the
first and second lines) and a right-aligned paragraph, printed in Word and
measured with `muse.sh read`. They cover: each of the six twips attributes
alone at 16 values from −40000 to 40000; pairs on one level; the same
attribute at defaults/base/style/direct; different names for one slot at
different levels; each `*Chars` attribute alone; twips against characters
on one level and across levels; and a subset across modes, fonts, paper
and sizes. The predictor `question-1.py` currently gets 384 of the 396
right to half a dot; the 12 wrong are Calibri at 10 pt and 18 pt, where
its first baseline is a dot out (see below).

Examples of the slot rule: `w:left="720" w:start="1440"` indents 72 pt;
style `w:start="1440"` with direct `w:left="720"` indents 36 pt (the direct
level wins the slot); style `w:left="720"` with direct `w:start="0"`
indents nothing; `w:firstLine="720" w:hanging="0"` has no first-line
offset; style `w:leftChars="200"` with direct `w:left="720"` indents 24 pt
at 12 pt.

## Not tested yet

- Character-slot precedence pairs and zero-cancelling across levels, the
  character size when runs/defaults/styles disagree, character and table
  styles, the Normal style, attribute order in the XML, and spacing
  variants: documents are printed or queued, results not yet read.
- Baseline place at sizes other than 12 pt in fonts other than Calibri,
  and Calibri's baseline at 10/18 pt is a dot from the script's rule.
- Right-to-left paragraphs, mirrored indents, tabs, numbering, tables,
  columns, frames and objects are outside this question's frame.
