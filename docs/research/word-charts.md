# Charts

Rules measured in Word for `c:chartSpace` drawing (issue #19).

## Interior gridlines sit on printer dots

A flat chart's interior major gridlines are drawn on whole dots of a 600 dpi
printer (0.12 pt), in page coordinates, wherever the chart sits. The plot's
top and bottom edges and the gridlines' ends along the plot stay where the
layout puts them, off the dots.

Evidence: every interior gridline in the 11 documents named in issue #19 is
on a dot (for example 256.08, 234.36 and 212.52 pt in
`layout__long_legendentry`, whose plot edges are 81.85 and 299.65 pt), and
synthetic charts printed in Word at four page offsets: moving the chart
0.15 pt down moved its gridlines 0.12 pt, onto the next dot. A bar's edges
are on dots too, except the edge on the baseline, which stays with the axis
(bar tops 114.0, 114.24, 115.2 and 118.2 pt in those synthetic charts, the
baseline at 311.85, 312.0, 313.0 and 316.0 pt).

Not checked: tilted and eyed (3-D) gridlines, minor gridlines, and axis tick
marks at gridline positions.

## A chart's background is white unless it says no fill

Word fills the whole chart area white when the chart space has no `c:spPr`
fill of its own (`ooxmlexport__chart-prop`,
`ooxmlexport__chart-in-footer`, and synthetic charts with no style or theme).
An explicit `a:noFill` in the chart space's `c:spPr` leaves it unfilled.

## Pie slices are cubic arcs split every 90° from the slice's start

Word draws a pie or doughnut slice's rim as cubic Bézier arcs of at most
90°, split from the slice's own start, not at quadrant boundaries and not
as a polyline. In `layout__outside_long_data_label` the 45° slice is one
cubic and the 315° slice, starting at -45°, is four ending at 45°, 135°,
225° and 270°; the control points are the standard arc approximation,
`4/3·tan(Δ/4)` of the radius along each tangent (15.65 pt at radius 59 pt
for 45°, 32.58 pt for 90°).

## Custom data labels: paragraphs are lines, fields are the point's

A point's own data label (`c:dLbl/c:tx/c:rich`) shows its paragraphs as
separate lines. An `a:fld` in it is replaced by the point's data:
`type="VALUE"` is the value, `type="PERCENTAGE"` its share of the series
total as a whole percent, and a type Word doesn't know (including
`CATEGORY`, `SERIES` and their `_NAME` forms) shows as `[]`, whatever text
the field carries. Evidence: synthetic pie charts with values 1 and 3
printed in Word (`chartlabel1`–`chartlabel5.docx`): "Custom label" over
"25%", `P=25%`, `V=1`, `C=[]`, `S=[]`, and an unknown field between words
as `[]`. The corpus document `layout__tdf134866` has the same shape
("Cusom label" over a `PERCENTAGE` field, 100% for its single slice).

Not checked: `VALUE` formatting under a label number format, percentage
rounding at halves, and labels on chart kinds other than pie.

## A series with no name is "Series1"

A series whose file gives it no `c:tx` is named `Series1`, `Series2`, …
with no space, in the legend and wherever its name is shown
(`layout__tdf75659`, whose three unnamed series Word legends as Series1–3;
documents that store "Series 1" in `c:tx` keep the space). Not checked:
the name in a data-label series-name field, and other UI languages.


## The category axis can turn its labels

`c:catAx/c:txPr/a:bodyPr` `rot` turns the category labels by that many
60000ths of a degree (`-60000000` is Word's "not turned", on 24 of the 36
category axes in the test documents; the one turned example,
`layout__xaxis-labelbreak`, is -5400000, upright). Upright labels wrap
where they would take more than half the height left for plot and labels:
in that document the 432×183 pt chart's single long label wraps into three
lines of 78.5 pt, the plot takes the other half (81.2 pt tall, its bottom
163.12 pt on the page), and the label lines stand at x 279.81, 290.80 and
301.79 pt. Not checked: slanted explicit angles (-45°/45°) against Word,
turned value-axis labels, and turned labels on bar charts.
