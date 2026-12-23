//! Word cuts a picture to its shape (`pic:spPr` geometry); its line stands just outside the shape,
//! with sharp corners, and goes into its holes. Measured in Word on 72 by 48 pt pictures.

use std::sync::Arc;

use quire_layout::geom::{cut_picture, picture_clip, picture_outline};
use quire_model::{Geom, ImageAdjust, LineDash, PictureOutline};

fn shaped(geom: Geom, line: f32) -> ImageAdjust {
    let outline = PictureOutline { color: 0xFF0000FF, width: line, dash: LineDash::Solid };
    ImageAdjust { shape: Some(Arc::new(geom)), outline: Some(outline), ..Default::default() }
}

fn preset(name: &str) -> Geom {
    Geom::Preset(name.into(), Vec::new())
}

/// The width and height of the box around `lines`.
fn size(lines: &[Vec<[f32; 2]>]) -> (f32, f32) {
    let span = |i: usize| {
        let at = || lines.iter().flatten().map(|p| p[i]);
        at().fold(f32::MIN, f32::max) - at().fold(f32::MAX, f32::min)
    };
    (span(0), span(1))
}

#[test]
fn a_shaped_pictures_line_stands_around_the_shape() {
    let triangle = Geom::Paths(vec![(100.0, 100.0, "M0 0 L100 50 L0 100 Z".into(), true, true)]);
    for (geom, line, w, h) in [
        (preset("ellipse"), 8.0, 80.0, 56.0),
        (preset("roundRect"), 8.0, 80.0, 56.0),
        (preset("star5"), 4.0, 88.66, 57.16),
        (preset("donut"), 1.0, 73.0, 49.0),
        // (A shape with a line inside it has its lines on its edges.)
        (preset("foldedCorner"), 1.0, 72.0, 48.0),
        (triangle, 8.0, 88.65, 59.1),
    ] {
        let (_, lines, closed) = picture_outline(&shaped(geom.clone(), line), 10.0, 20.0, 72.0, 48.0).unwrap();
        let got = size(&lines);
        assert!((got.0 - w).abs() < 0.3 && (got.1 - h).abs() < 0.3, "{geom:?}: {got:?}, in Word {w} by {h}");
        assert_eq!(closed, geom != preset("foldedCorner"));
    }
}

#[test]
fn a_shaped_picture_is_cut_to_it() {
    let clip = picture_clip(&shaped(preset("ellipse"), 1.0), 10.0, 20.0, 72.0, 48.0).unwrap();
    let (w, h) = size(&clip);
    assert!((w - 72.0).abs() < 0.1 && (h - 48.0).abs() < 0.1);
    assert!(clip[0].iter().all(|p| (((p[0] - 46.0) / 36.0).hypot((p[1] - 44.0) / 24.0) - 1.0).abs() < 0.01));
    assert!(picture_clip(&ImageAdjust::default(), 10.0, 20.0, 72.0, 48.0).is_none());
    // A line has nothing of the picture.
    assert!(picture_clip(&shaped(preset("line"), 1.0), 0.0, 0.0, 72.0, 48.0).unwrap().is_empty());
}

/// The app cuts the pixels: of the half of the picture left by its crop here.
#[test]
fn pixels_are_cut_to_the_shape() {
    let adjust = ImageAdjust { cut: Some((1.0, [0.5, 0.0, 0.0, 0.0])), ..shaped(preset("ellipse"), 1.0) };
    let (w, h, px) = cut_picture(&adjust, 4, 2, vec![255; 32]);
    let alpha = |x: f32, y: f32| px[((y * h as f32) as usize * w as usize + (x * w as f32) as usize) * 4 + 3];
    assert_eq!((alpha(0.75, 0.5), alpha(0.52, 0.03), alpha(0.98, 0.97), alpha(0.25, 0.5)), (255, 0, 0, 0));
    let covered = px.iter().skip(3).step_by(4).map(|&a| a as f32 / 255.0).sum::<f32>() / (w * h) as f32;
    assert!((covered * 2.0 - std::f32::consts::FRAC_PI_4).abs() < 0.01, "{covered}");
}
