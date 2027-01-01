# Formulas (Office Math)

Rules measured in Word, mostly at 12 pt in Cambria Math, with small synthetic
documents printed in Word (`nary-forms`, `frac-forms`, `delim-forms`,
`delim-heights`, `advances`, `script-forms`, `bar-sizes`, `corr`) and checked
against Word's stored PDFs of the corpus documents in issue #22. One printer
dot is 0.12 pt.

## Italic correction before a binary operator

A letter's italic correction is kept before a binary operator, as before a
relation or a closing fence; it is dropped only before a letter or digit.
In `corr` at 12 pt, Word's 𝑥 in 𝑥+𝑦 advances 9.48 pt and in 𝑥×𝑦 9.48 pt:
the letter's advance, its italic correction and the 4/18 em binary gap
together. Quire dropped the correction there, so 𝑥 in the radical of
`math-rad` and the sum of `math-nary` advanced 9.0 pt where Word has 9.36.
Not checked: corrections before unary signs and punctuation at other sizes.

## Fence height

Word's bracket around a 2-row matrix at 12 pt is the 1.641 em form (ink
19.6 pt tall in `delim-forms`), which Quire already chose. Sizing the fence
by the enclosed box's ascent and descent instead chose 2.524 em and made
six corpus documents worse in compare, so that was dropped. Excluding the
fence from the line's height also made documents worse (`math-d`'s baseline
moved), so that was dropped too. Not checked: assembled fences for 3- and
4-row matrices, which Word builds from pieces, and fences drawn as glyphs
rather than shapes.

## Bars on printer dots

The bars of fractions and roots and over/under bars are printed with their
edges on whole 600 dpi dots, each edge rounded separately. At 12 pt Word's
fraction, radical and over bars are all 0.84 pt (7 dots) thick in
`bar-sizes` and the corpus documents; Quire drew the exact 0.78 pt
(6.5 dots). Not checked: bars on turned pages, which keep exact edges, and
bar widths, which follow the enclosed box.

## Empty limit slots

An empty upper or lower limit slot of a large operator keeps its room
unless hidden, whether or not there is an operand. At 12 pt in probes
`nary-empty-limits`/`nary-full`/`nary-hidden`, Word's baseline is at
98.3/95.9/88.7 pt; the empty slots add 9.48 pt above and below at 12 pt,
as already measured for an empty operand. Not checked: integrals and
limits beside the operator in text.

## One-row matrices

A one-row matrix is centred on the math axis like a taller one. In probes
`delim-par/brk/brc/bar-1row` at 12 pt, Word's digits sit 1.08 pt below the
fence baseline; sitting the row on the baseline put them 0.48 pt high.
Not checked: one-row equation arrays without fences.

## Fraction height and control size

The room above a fraction's numerator is 0.17 em of the paragraph size,
not of the fraction's `m:ctrlPr` size. Probes `frac-ctrl20` and
`frac-ctrl8` in 12 pt text sat 1.2 pt high and 0.66 pt low with the
control size; `math-font-size-mixed` (20 pt control, 12 pt runs) is the
corpus case. Not checked: nested fractions with their own control sizes.
