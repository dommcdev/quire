//! Soft copies of a shape drawn behind it: its glow, and a blurred shadow.

use std::hash::{Hash, Hasher};

use quire_model::{ShapePart, ShapeShadow};
use rustc_hash::FxHasher;

use crate::geom::{self, Contour};

/// A mask is at most this many cells wide or high.
const SHAPE_CELLS: (f32, f32) = (256.0, 0.0);
/// Letters are finer.
const LETTER_CELLS: (f32, f32) = (1200.0, 0.3);

/// What a shape paints (its fill, and its outline's stroke), grown and then blurred.
pub struct Halo {
    paths: Vec<Vec<Contour>>,
    /// Whether the fill and the outline are painted, and how wide the outline is.
    fill: bool,
    line_w: f32,
    grow: f32,
    /// The blur's standard deviation in points.
    sigma: f32,
    /// `0xRRGGBBAA`.
    pub color: u32,
    fade: Option<Fade>,
    /// The most and the smallest cells its mask has.
    cells: (f32, f32),
    /// The picture's pixel size in points, for a shape's shadow or glow.
    pitch: Option<f32>,
}

/// The pixel size of the picture Word prints for a blurred shadow of `blur` points
/// (a glow's radius counts half): 0.36pt up to 2pt of blur, then a multiple of
/// 0.36pt growing with the blur — 0.72 at 3–5pt, 1.08 at 6–8, 1.44 at 10, 1.8 at
/// 12, 2.16 at 16, 3.24 at 24, 4.32 at 32 (measured in Word on probe shapes; at
/// 20pt Word used 2.52pt where this gives 2.88, unexplained).
fn pitch(blur: f32) -> f32 {
    0.36 * (blur * 3.0 / 8.0).ceil().max(1.0)
}

/// How a reflection of letters fades: nothing over `top`, and between two heights from one opacity
/// to another.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Fade {
    pub top: f32,
    pub from: [f32; 2],
    pub to: [f32; 2],
}

impl Fade {
    fn at(&self, y: f32) -> f32 {
        let ([y0, a0], [y1, a1]) = (self.from, self.to);
        if y < self.top { 0.0 } else { a0 + (a1 - a0) * ((y - y0) / (y1 - y0).max(1e-3)).clamp(0.0, 1.0) }
    }
}

/// An opacity mask covering `rect` (x, y, width, height from the part's corner, in points).
pub struct Mask {
    pub rect: [f32; 4],
    pub cols: usize,
    pub rows: usize,
    pub alpha: Vec<u8>,
}

/// The shadow of what's painted in `paint` is as see-through as that is (measured in Word).
pub fn shadow_color(color: u32, paint: Option<u32>) -> u32 {
    (color & !0xFF) | ((color & 0xFF) * paint.map_or(0xFF, |p| p & 0xFF) + 127) / 0xFF
}

/// The outlines of a part of `w` by `h` where its shadow falls, `scale` to the point. One that
/// turns with the shape goes by the shape's own box, another by the box around the turned shape
/// (measured in Word).
pub fn shadow_paths(part: &ShapePart, s: &ShapeShadow, w: f32, h: f32, scale: f32) -> Vec<Vec<geom::Contour>> {
    let mut paths = geom::part_paths(part, w, h);
    let s = ShapeShadow { dx: s.dx * scale, dy: s.dy * scale, ..*s };
    let (sin, cos) = part.rot.to_radians().sin_cos();
    let (fx, fy) = (if part.flip_h { -1.0 } else { 1.0 }, if part.flip_v { -1.0 } else { 1.0 });
    let (bw, bh) = ((w * cos).abs() + (h * sin).abs(), (w * sin).abs() + (h * cos).abs());
    for p in paths.iter_mut().flatten().flat_map(|c| c.places_mut()) {
        let (x, y) = (p[0] - w / 2.0, p[1] - h / 2.0);
        *p = if s.turns {
            let (x, y) = ((x * cos + y * sin) * fx, (y * cos - x * sin) * fy);
            let [x, y] = s.transform_point(x + w / 2.0, y + h / 2.0, w, h);
            let (x, y) = ((x - w / 2.0) * fx, (y - h / 2.0) * fy);
            [w / 2.0 + x * cos - y * sin, h / 2.0 + x * sin + y * cos]
        } else {
            let [x, y] = s.transform_point(x + bw / 2.0, y + bh / 2.0, bw, bh);
            [x + (w - bw) / 2.0, y + (h - bh) / 2.0]
        };
    }
    paths
}

/// The soft copies behind a part of `w` by `h` points, the furthest back first.
pub fn halos(part: &ShapePart, w: f32, h: f32) -> Vec<Halo> {
    let fill = part.fill.is_some() || part.effects.gradient.is_some() || part.image.is_some();
    let glow = part.effects.glow.filter(|g| g.0 > 0.0);
    // A see-through shadow is a picture even with no blur; an opaque sharp one is a
    // real outline (measured in Word: lab shadows with alpha are pictures at
    // 0.36pt a pixel, the opaque one is two filled paths).
    let shadow = part.effects.shadow.filter(|s| s.blur > 0.0 || shadow_color(s.color, if fill { part.fill } else { part.line }) & 0xFF < 0xFF && !part.effects.pen.old);
    if !fill && part.line.is_none() || glow.is_none() && shadow.is_none() {
        return Vec::new();
    }
    let line_w = part.line.map_or(0.0, |_| part.line_w.max(0.25));
    let paths = geom::part_paths(part, w, h);
    let mut out = Vec::new();
    if let Some(s) = shadow {
        let paths = shadow_paths(part, &s, w, h, 1.0);
        // Word's blur spreads by a third of `blurRad` around the outline.
        out.push(Halo { paths, fill, line_w, grow: 0.0, sigma: s.blur / 3.0, color: shadow_color(s.color, if fill { part.fill } else { part.line }), fade: None, cells: SHAPE_CELLS, pitch: Some(pitch(s.blur)) });
    }
    if let Some((radius, color)) = glow {
        // The glow is half gone at half its radius, and spreads by a sixth of it there.
        out.push(Halo { paths, fill, line_w, grow: radius / 2.0, sigma: radius / 6.0, color, fade: None, cells: SHAPE_CELLS, pitch: Some(pitch(radius / 2.0)) });
    }
    out
}

impl Halo {
    /// A soft copy of letters, a path each.
    pub(crate) fn of_letters(paths: Vec<Vec<Contour>>, grow: f32, sigma: f32, color: u32, fade: Option<Fade>) -> Halo {
        Halo { paths, fill: true, line_w: 0.0, grow, sigma, color, fade, cells: LETTER_CELLS, pitch: None }
    }

    /// Identifies the mask, for caching.
    pub fn key(&self) -> u64 {
        let mut s = FxHasher::default();
        self.fill.hash(&mut s);
        [self.line_w, self.grow, self.sigma].map(f32::to_bits).hash(&mut s);
        if let Some(f) = &self.fade {
            [f.top, f.from[0], f.from[1], f.to[0], f.to[1]].map(f32::to_bits).hash(&mut s);
        }
        for path in &self.paths {
            path.len().hash(&mut s);
            for c in path {
                (c.closed, c.fill, c.stroke, c.points.len()).hash(&mut s);
                c.points.iter().for_each(|p| p.map(f32::to_bits).hash(&mut s));
            }
        }
        s.finish()
    }

    /// The box around each path's points.
    fn boxes(&self) -> Vec<[f32; 4]> {
        let grow = |b: [f32; 4], p: &[f32; 2]| [b[0].min(p[0]), b[1].min(p[1]), b[2].max(p[0]), b[3].max(p[1])];
        self.paths.iter().map(|path| path.iter().flat_map(|c| &c.points).fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], grow)).collect()
    }

    /// How far `(x, y)` is from what's painted (0 inside it), if no further than `near`.
    fn distance(&self, x: f32, y: f32, boxes: &[[f32; 4]], mut near: f32) -> f32 {
        for (path, b) in self.paths.iter().zip(boxes) {
            let (dx, dy) = ((b[0] - x).max(x - b[2]).max(0.0), (b[1] - y).max(y - b[3]).max(0.0));
            if dx.hypot(dy) - self.line_w / 2.0 > near {
                continue;
            }
            // Several outlines filled together leave holes where they overlap.
            let mut odd = false;
            for c in path {
                let filled = self.fill && c.fill && c.points.len() >= 3;
                let stroked = self.line_w > 0.0 && c.stroke;
                if !filled && !stroked {
                    continue;
                }
                let half = if stroked { self.line_w / 2.0 } else { 0.0 };
                let n = c.points.len();
                let edges = if c.closed || filled { n } else { n.saturating_sub(1) };
                let mut d2 = f32::MAX;
                for i in 0..edges {
                    let ([ax, ay], [bx, by]) = (c.points[i], c.points[(i + 1) % n]);
                    if filled && (ay > y) != (by > y) && x < ax + (y - ay) / (by - ay) * (bx - ax) {
                        odd = !odd;
                    }
                    let (vx, vy, px, py) = (bx - ax, by - ay, x - ax, y - ay);
                    let t = ((px * vx + py * vy) / (vx * vx + vy * vy).max(1e-9)).clamp(0.0, 1.0);
                    d2 = d2.min((px - t * vx).powi(2) + (py - t * vy).powi(2));
                }
                near = near.min((d2.sqrt() - half).max(0.0));
            }
            if odd {
                return 0.0;
            }
        }
        near
    }

    pub fn mask(&self) -> Option<Mask> {
        let boxes = self.boxes();
        let b = boxes.iter().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |b, p| [b[0].min(p[0]), b[1].min(p[1]), b[2].max(p[2]), b[3].max(p[3])]);
        // Word's picture box is the painted box grown by the blur (or glow radius)
        // and half the outline, plus a dot, with its edges on whole dots of a
        // 600dpi printer (0.12pt); `room` is that growth before the dot.
        let room = self.grow + self.line_w / 2.0 + self.sigma * 3.0 + if self.pitch.is_some() { 0.12 } else { 0.0 };
        let (mut x0, mut y0) = (b[0] - room, b[1] - room);
        let (mut w, mut h) = (b[2] + room - x0, b[3] + room - y0);
        if self.pitch.is_some() {
            let grid = |v: f32, up: bool| if up { (v / 0.12).ceil() * 0.12 } else { (v / 0.12).floor() * 0.12 };
            let (x1, y1) = (grid(x0 + w, true), grid(y0 + h, true));
            (x0, y0) = (grid(x0, false), grid(y0, false));
            (w, h) = (x1 - x0, y1 - y0);
        }
        if !(w > 0.0 && h > 0.0) {
            return None;
        }
        // Three box blurs of `r` cells either way come to a normal one of this deviation.
        let deviation = |r: f32| ((2.0 * r + 1.0).powi(2) - 1.0).sqrt() / 2.0;
        let cell = match self.pitch {
            Some(p) => p,
            None => (self.sigma / deviation(3.0)).max(w.max(h) / self.cells.0).max(self.cells.1),
        };
        let least = if self.fade.is_some() || self.sigma == 0.0 { 0 } else { 1 };
        let most = if self.pitch.is_some() { 16 } else { 3 };
        let r = (least..=most).min_by(|&a, &b| (deviation(a as f32) * cell - self.sigma).abs().total_cmp(&(deviation(b as f32) * cell - self.sigma).abs()))?;
        let (cols, rows) = match self.pitch {
            Some(p) => (((w / p).round() as usize).max(1), ((h / p).round() as usize).max(1)),
            None => ((w / cell).ceil() as usize, (h / cell).ceil() as usize),
        };
        let cell = if self.pitch.is_some() { w / cols as f32 } else { cell };
        let mut a = vec![0.0f32; cols * rows];
        for (i, v) in a.iter_mut().enumerate() {
            let (x, y) = (x0 + ((i % cols) as f32 + 0.5) * cell, y0 + ((i / cols) as f32 + 0.5) * cell);
            let d = self.distance(x, y, &boxes, self.grow + cell);
            *v = if d == 0.0 { 1.0 } else { ((self.grow - d) / cell + 0.5).clamp(0.0, 1.0) };
        }
        let mut line = Vec::new();
        for _ in 0..3 {
            for y in 0..rows {
                blur(&mut a, y * cols, 1, cols, r, &mut line);
            }
            for x in 0..cols {
                blur(&mut a, x, cols, rows, r, &mut line);
            }
        }
        if let Some(f) = &self.fade {
            for (y, row) in a.chunks_mut(cols).enumerate() {
                let k = f.at(y0 + (y as f32 + 0.5) * cell);
                row.iter_mut().for_each(|v| *v *= k);
            }
        }
        let alpha = a.into_iter().map(|v| (v * 255.0).round() as u8).collect();
        Some(Mask { rect: if self.pitch.is_some() { [x0, y0, w, h] } else { [x0, y0, cols as f32 * cell, rows as f32 * cell] }, cols, rows, alpha })
    }
}

/// How many cells either way three box blurs take to come near a normal one of `sigma` cells.
pub(crate) fn blur_cells(sigma: f32) -> usize {
    (((4.0 * sigma * sigma + 1.0).sqrt() - 1.0) / 2.0).round() as usize
}

/// Averages each of the `n` cells from `start`, `step` apart, with `r` cells either side.
pub(crate) fn blur(a: &mut [f32], start: usize, step: usize, n: usize, r: usize, line: &mut Vec<f32>) {
    line.clear();
    line.extend((0..n).map(|i| a[start + i * step]));
    let at = |i: usize| line.get(i).copied().unwrap_or(0.0);
    let mut sum: f32 = (0..r).map(at).sum();
    for i in 0..n {
        sum += at(i + r) - if i > r { at(i - r - 1) } else { 0.0 };
        a[start + i * step] = sum / (2 * r + 1) as f32;
    }
}
