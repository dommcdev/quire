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

