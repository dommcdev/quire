//! Soft edges, glows, reflections and side views of pictures (measured in Word).
use quire_layout::{geom::picture_pixels, picture::layers};
use quire_model::*;

/// The opacity of a red picture of 216 by 144 points with `effects`, by points from its corner, in
/// its layer `n`.
fn opacity(effects: PictureEffects, n: usize) -> impl Fn(f32, f32) -> f32 {
    let (made, _) = layers(&ImageAdjust { effects, ..Default::default() }, [0.0; 4], 216.0, 144.0);
    let (a, [x0, y0, w, h]) = made[n];
    let (cols, rows, px) = picture_pixels(&a, 30, 20, [255, 0, 0, 255].repeat(600));
    move |x, y| {
        let (i, j) = (((x - x0) / w * cols as f32).floor(), ((y - y0) / h * rows as f32).floor());
        let inside = i >= 0.0 && j >= 0.0 && i < cols as f32 && j < rows as f32;
        if inside { px[((j as u32 * cols + i as u32) * 4 + 3) as usize] as f32 / 255.0 } else { 0.0 }
    }
}

fn near(got: f32, word: f32) {
    assert!((got - word).abs() < 0.07, "{got} for {word}");
}

#[test]
fn soft_edges_fade_inwards() {
    let at = opacity(PictureEffects { soft: 10.0, ..Default::default() }, 0);
    for (x, word) in [(1.25, 0.02), (5.25, 0.18), (8.25, 0.48), (10.25, 0.73), (13.25, 0.93), (30.0, 1.0)] {
        near(at(x, 72.0), word);
    }
}

#[test]
fn a_glow_surrounds() {
    let at = opacity(PictureEffects { glow: Some((18.0, 0x0000FF66)), ..Default::default() }, 0);
    for (x, word) in [(-14.75, 0.01), (-9.75, 0.15), (-6.75, 0.3), (-2.75, 0.39)] {
        near(at(x, 72.0), word);
    }
}

#[test]
fn a_reflection_fades() {
    let r = TextReflection { blur: 0.0, dist: 4.0, start: [0.8, 0.2], end: [0.2, 0.8], sy: -1.0 };
    let at = opacity(PictureEffects { reflection: Some(r), ..Default::default() }, 0);
    for (y, word) in [(2.0, 0.0), (6.0, 0.8), (24.25, 0.8), (54.25, 0.65), (76.25, 0.49), (112.25, 0.25), (134.0, 0.2)] {
        near(at(108.0, 144.0 + y), word);
    }
}

#[test]
fn a_camera_at_a_side_slants() {
    // `isometricRightUp`: its right edge is higher.
    let at = opacity(PictureEffects { camera: Some([[0.7071, 0.0], [-0.4082, 0.8165]]), ..Default::default() }, 0);
    near(at(108.0 + 70.0, 72.0 - 28.6), 1.0);
    near(at(108.0 + 70.0, 72.0 + 40.0), 0.0);
    near(at(108.0 + 80.0, 72.0), 0.0);
}
