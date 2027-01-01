# Shadows, glow and gradients of shapes

Measured in Word with a lab of random one-shape documents (72 documents, modes 14
and 15, every fill × effect combination, then a second 72 with a new seed) and
targeted probes. The lab script writes the documents; scoring counts, per document,
whether a picture and a PDF gradient are present as in Word, the picture's box and
pixel size, and the filled-path count.

## When Word makes a picture, and when a real gradient

| Fill | Effect | Word prints |
| --- | --- | --- |
| Linear gradient | none | Real PDF shading (type 2), no picture. Alpha stops: a second shading for the alpha. |
| Circle path gradient | none | Real radial shading (type 3), centre of the box, radius half the diagonal, whatever `fillToRect` says. |
| Rect or shape path gradient | none | A tiling pattern holding a picture of the gradient (about 96 dpi), clipped by the outline. |
| Gradient (linear/circle) | glow, blurred shadow, inner shadow, reflection, sharp shadow | The shading, plus a picture for the effect. |
| Gradient | soft edge | One picture, no shading: the whole shape is rasterized. |
| Solid or no fill | none | Paths only. |
| Solid | glow, blurred shadow, inner shadow, reflection, soft edge | An effect picture; the shape's own path too, except soft edge (picture only). |
| Solid | sharp shadow | A picture if the shadow is see-through; real filled paths if it is opaque. |
| No fill | glow, inner shadow, reflection, soft edge, blurred shadow | Often no picture at all; it depends on the outline. |

## Linear gradients

The stops run across the whole shape box: the first stop at one side's projection
on the gradient direction, the last at the other side's, whatever outline is inside
the box (a triangle's gradient does not reach the last stop at its top vertex).
The direction is `a:lin/@ang`; `scaled` skews it by the box's aspect
(direction ∝ (cos·h, sin·w)); it turns with the shape unless
`a:gradFill/@rotWithShape="0"` (no attribute turns too). Word's own shading vector
is a mirrored multiple (1×, 2× or 3× the box span, depending on angle and turn)
with a palindromic function, so the colours across the box are the plain gradient.
31 lab shapes at angles 0–315°, scaled and not, turned 0/30/90°, all fit this;
probe shapes confirmed `rotWithShape="0"` keeps the direction on the page.

Not checked: flipped shapes (the direction is flipped with the shape in Quire),
VML gradients on turned shapes, and two-stop gradients in some documents, where
Word writes a sampled function and the colours ease slightly instead of running
straight (largest step 9/255 in `effectextent-margin`).

## Effect pictures: box and pixel size

The picture box is the painted box (the shadow's silhouette, or the shape for a
glow) grown by the blur — a glow's radius for a glow — plus half the outline
width and a dot, with edges on whole dots of a 600 dpi printer (0.12 pt).

The pixel size grows with the blur (a glow's radius counts half): 0.36 pt up to
2 pt of blur, then a multiple of 0.36 pt — 0.72 at 3–5 pt, 1.08 at 6–8, 1.44 at
10, 1.8 at 12, 2.16 at 16, 3.24 at 24, 4.32 at 32. At 20 pt Word used 2.52 pt
where the formula in the code gives 2.88; unexplained. Sharp, inner, soft-edge
and reflection pictures are 0.36 pt a pixel. Judged by box, pixel size and largest
colour step, not by eye.

## Not yet built

Rect/shape path gradients as pictures, shape soft edge, inner shadow and
reflection (parsed for pictures, not yet for shapes), text effects (`w14:`)
beyond what carries over, and the exact alpha profile of a blurred picture
(Quire's blur is a normal one of a third of `blurRad`, as before).
