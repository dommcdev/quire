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

## Pie slices are cubic arcs split at quadrants

Word draws a pie or doughnut slice's rim as cubic Bézier arcs, split where
the rim crosses a quadrant boundary (top, right, bottom, left), not as a
polyline. In `layout__outside_long_data_label` the 45° slice is one cubic
and the 315° slice is four (90°, 90°, 90°, 45°); the control points are the
standard arc approximation, `4/3·tan(Δ/4)` of the radius along each tangent
(15.65 pt at radius 59 pt for 45°).
