//! Effects of a picture's pixels: soft edges, a glow, a reflection and a view of it from the side.
//! Each is a picture of its own, as in Word's PDFs. Measured in Word.

use quire_model::{Image, ImageAdjust, PictureLayer};

use crate::halo::{blur, blur_cells};

/// Word rounds the origin and the retained size separately, then keeps the
/// resulting rectangle inside the source bitmap. Negative crops add space.
pub fn whole_pixels(mut crop: [f32; 4], size: (u32, u32)) -> [f32; 4] {
    for (i, n) in [size.0, size.1].into_iter().enumerate() {
        let (start, end) = (crop[i], crop[i + 2]);
        if start >= 0.0 && end >= 0.0 && start + end < 1.0 {
            // Recover DrawingML's thousandths of a percent before rounding ties.
            let units = |x: f32| (x * 100_000.0).round() as u64;
            let pixels = |v: u64| ((v * n as u64 + 50_000) / 100_000) as u32;
            let kept = pixels(100_000u64.saturating_sub(units(start) + units(end)));
            if kept > 0 {
                let first = pixels(units(start)).min(n - kept);
                crop[i] = first as f32 / n as f32;
                crop[i + 2] = (n - kept - first) as f32 / n as f32;
            }
        }
    }
    crop
}

/// The size of a layer's pixels in points, and the most of them there are side by side.
const CELL: f32 = 0.36;
const MOST: f32 = 1200.0;

/// Where the picture's points come to be, from its centre.
type Turn = [[f32; 2]; 2];

/// Mirrored, then turned, then seen by the camera.
fn turn(a: &ImageAdjust) -> Turn {
    let (sin, cos) = a.rot.to_radians().sin_cos();
    let (fx, fy) = (if a.flip_h { -1.0 } else { 1.0 }, if a.flip_v { -1.0 } else { 1.0 });
    let [[ax, bx], [ay, by]] = a.effects.camera.unwrap_or([[1.0, 0.0], [0.0, 1.0]]);
    let see = |x: f32, y: f32| [ax * x + bx * y, ay * x + by * y];
    let (x, y) = (see(cos * fx, sin * fx), see(-sin * fy, cos * fy));
    [[x[0], y[0]], [x[1], y[1]]]
}

/// Half the size of the box around a picture of `w` by `h` turned so.
fn half([x, y]: Turn, w: f32, h: f32) -> [f32; 2] {
    [x, y].map(|r| ((r[0] * w).abs() + (r[1] * h).abs()) / 2.0)
}

/// A layer's box, from the corner of the picture's.
fn layer_box(a: &ImageAdjust, layer: PictureLayer, w: f32, h: f32) -> [f32; 4] {
    let [hx, hy] = half(turn(a), w, h);
    let (x, y) = (w / 2.0 - hx, h / 2.0 - hy);
    let out = |by: f32| [x - by, y - by, 2.0 * (hx + by), 2.0 * (hy + by)];
    match layer {
        PictureLayer::Picture => out(1.0),
        PictureLayer::Glow => out(a.effects.glow.map_or(0.0, |g| g.0) + 1.0),
        PictureLayer::Reflection => {
            let r = a.effects.reflection.unwrap_or_default();
            // It ends where it's gone.
            let end = if r.end[0] * 255.0 < 1.0 { r.end[1].clamp(0.0, 1.0) } else { 1.0 };
            [x - r.blur, y + 2.0 * hy + r.dist, 2.0 * (hx + r.blur), 2.0 * hy * r.sy.abs() * end + if end < 1.0 { 0.0 } else { r.blur }]
        }
    }
}

/// The pictures that show the effects of one of `w` by `h` points cropped by `crop`, the furthest
/// back first, and their boxes from the corner of its own. The last stands for the picture itself
/// if the second value is true.
pub fn layers(a: &ImageAdjust, crop: [f32; 4], w: f32, h: f32) -> (Vec<(ImageAdjust, [f32; 4])>, bool) {
    let e = &a.effects;
    let own = e.soft > 0.0 || e.camera.is_some();
    let kinds = [(PictureLayer::Reflection, e.reflection.is_some()), (PictureLayer::Glow, e.glow.is_some()), (PictureLayer::Picture, own)];
    let cut = a.shape.map(|_| ((w / h.max(0.01) * 100.0).round() / 100.0, crop));
    let made = kinds.into_iter().filter(|k| k.1).map(|(k, _)| (ImageAdjust { layer: Some((k, [w, h], crop)), cut, ..*a }, layer_box(a, k, w, h)));
    (made.filter(|(_, b)| b[2] > 0.1 && b[3] > 0.1).collect(), own)
}

/// The pixels of the layer that `a` is, from the picture's `w` by `h` ones.
pub(crate) fn layer_pixels(a: &ImageAdjust, w: u32, h: u32, px: Vec<u8>) -> (u32, u32, Vec<u8>) {
    let (Some((layer, [pw, ph], crop)), true) = (a.layer, w > 0 && h > 0) else { return (w, h, px) };
    let e = &a.effects;
    let [x0, y0, bw, bh] = layer_box(a, layer, pw, ph);
    let cell = CELL.max(bw.max(bh) / MOST);
    let (cols, rows) = (((bw / cell).round() as usize).max(1), ((bh / cell).round() as usize).max(1));
    let (cx, cy) = (bw / cols as f32, bh / rows as f32);
    let t = turn(a);
    let det = t[0][0] * t[1][1] - t[0][1] * t[1][0];
    if det.abs() < 1e-4 {
        return (1, 1, vec![0; 4]);
    }
    let bottom = ph / 2.0 + half(t, pw, ph)[1];
    let mirror = (layer == PictureLayer::Reflection).then(|| e.reflection.unwrap_or_default());
    let (fx, fy, fw, fh) = Image::uncropped(crop, 0.0, 0.0, pw, ph);
    // Averages what of the picture is in each cell.
    let n = ((w as f32 / fw * cx).max(h as f32 / fh * cy).ceil() as usize).clamp(3, 8);
    let mut c = vec![[0.0f32; 4]; cols * rows];
    for (i, v) in c.iter_mut().enumerate() {
        for s in 0..n * n {
            let at = |k: usize, s: usize| k as f32 + (s as f32 + 0.5) / n as f32;
            let (x, mut y) = (x0 + at(i % cols, s % n) * cx, y0 + at(i / cols, s / n) * cy);
            if let Some(r) = mirror {
                y = bottom - (y - bottom - r.dist) / r.sy.abs().max(1e-3);
            }
            let (x, y) = (x - pw / 2.0, y - ph / 2.0);
            let (x, y) = ((t[1][1] * x - t[0][1] * y) / det + pw / 2.0, (t[0][0] * y - t[1][0] * x) / det + ph / 2.0);
            if !(0.0..pw).contains(&x) || !(0.0..ph).contains(&y) {
                continue;
            }
            let (sx, sy) = ((x - fx) / fw * w as f32, (y - fy) / fh * h as f32);
            if sx < 0.0 || sy < 0.0 || sx >= w as f32 || sy >= h as f32 {
                continue;
            }
            let p = &px[(sy as usize * w as usize + sx as usize) * 4..][..4];
            let k = p[3] as f32 / 255.0 / (n * n) as f32;
            *v = [v[0] + p[0] as f32 * k, v[1] + p[1] as f32 * k, v[2] + p[2] as f32 * k, v[3] + k];
        }
    }
    let soften = |a: &mut [f32], sigma: f32| {
        let (rx, ry) = (blur_cells(sigma / cx), blur_cells(sigma / cy));
        let mut line = Vec::new();
        for _ in 0..3 {
            (0..rows).for_each(|y| blur(a, y * cols, 1, cols, rx, &mut line));
            (0..cols).for_each(|x| blur(a, x, cols, rows, ry, &mut line));
        }
    };
    match layer {
        PictureLayer::Picture if e.soft > 0.0 => {
            // Half gone a bit less than the radius in.
            let gone = (e.soft * 0.9 - 0.6).max(0.0);
            let d = distances(&c, cols, rows, |a| a < 0.5);
            let mut m: Vec<f32> = d.iter().map(|d| (d - gone / cell).clamp(0.0, 1.0)).collect();
            soften(&mut m, e.soft / 3.0);
            c.iter_mut().zip(m).for_each(|(v, m)| *v = v.map(|v| v * m));
        }
        PictureLayer::Picture => {}
        PictureLayer::Glow => {
            let (radius, color) = e.glow.unwrap_or_default();
            let d = distances(&c, cols, rows, |a| a >= 0.5);
            let mut m: Vec<f32> = d.iter().map(|d| (radius / 2.0 / cell + 1.0 - d).clamp(0.0, 1.0)).collect();
            soften(&mut m, radius / 6.0);
            let ink = [color >> 24, color >> 16, color >> 8].map(|v| (v & 0xFF) as f32);
            let alpha = (color & 0xFF) as f32 / 255.0;
            c.iter_mut().zip(m).for_each(|(v, m)| *v = [ink[0], ink[1], ink[2], 1.0].map(|v| v * m * alpha));
        }
        PictureLayer::Reflection => {
            let r = e.reflection.unwrap_or_default();
            if blur_cells(r.blur / 3.0 / cell) > 0 {
                for i in 0..4 {
                    let mut one: Vec<f32> = c.iter().map(|v| v[i]).collect();
                    soften(&mut one, r.blur / 3.0);
                    c.iter_mut().zip(one).for_each(|(v, o)| v[i] = o);
                }
            }
            let tall = (bottom - (ph - bottom)) * r.sy.abs();
            for (y, row) in c.chunks_mut(cols).enumerate() {
                let at = (y as f32 + 0.5) * cy / tall.max(0.01);
                let k = r.start[0] + (r.end[0] - r.start[0]) * ((at - r.start[1]) / (r.end[1] - r.start[1]).max(1e-3)).clamp(0.0, 1.0);
                let k = if at > r.end[1] && r.end[0] * 255.0 < 1.0 { 0.0 } else { k };
                row.iter_mut().for_each(|v| *v = v.map(|v| v * k));
            }
        }
    }
    let out = c.iter().flat_map(|v| {
        let a = v[3].max(1e-6);
        [v[0] / a, v[1] / a, v[2] / a, v[3] * 255.0].map(|v| v.round().clamp(0.0, 255.0) as u8)
    });
    (cols as u32, rows as u32, out.collect())
}

/// How many cells each one is from the nearest whose opacity is `there`; what's past the edges is
/// see-through.
fn distances(c: &[[f32; 4]], cols: usize, rows: usize, there: impl Fn(f32) -> bool) -> Vec<f32> {
    const FAR: f32 = 1e12;
    let mut d: Vec<f32> = c.iter().map(|v| if there(v[3]) { 0.0 } else { FAR }).collect();
    let edge = there(0.0);
    // The lower envelope of a parabola over each cell, along the columns and then the rows.
    let mut pass = |start: usize, step: usize, n: usize| {
        let mut f: Vec<(f32, f32)> = (0..n).map(|i| (i as f32, d[start + i * step])).filter(|p| p.1 < FAR).collect();
        if edge {
            f.insert(0, (-1.0, 0.0));
            f.push((n as f32, 0.0));
        }
        let mut hull: Vec<(f32, f32, f32)> = Vec::new();
        for (x, y) in f {
            let mut from = f32::MIN;
            while let Some(&(px, py, pf)) = hull.last() {
                from = (y - py + x * x - px * px) / (2.0 * (x - px));
                if from > pf {
                    break;
                }
                hull.pop();
                from = f32::MIN;
            }
            hull.push((x, y, from));
        }
        let mut k = 0;
        for i in 0..n {
            while k + 1 < hull.len() && hull[k + 1].2 <= i as f32 {
                k += 1;
            }
            d[start + i * step] = hull.get(k).map_or(FAR, |h| h.1 + (i as f32 - h.0).powi(2));
        }
    };
    (0..cols).for_each(|x| pass(x, cols, rows));
    (0..rows).for_each(|y| pass(y * cols, 1, cols));
    d.into_iter().map(f32::sqrt).collect()
}
