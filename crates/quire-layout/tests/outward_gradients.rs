//! Gradients that go outwards: circles to the corners from the middle, boxes and outlines from a
//! point (measured in Word).
use quire_layout::geom::{compound_strips, part_paths};
use quire_model::*;

/// The colour painted at a point of a 160 by 90 shape, red in the middle and blue at the edge.
fn at(geom: &str, path: GradientPath, x: f32, y: f32) -> [u8; 3] {
    let mut part = ShapePart { rect: [0.0, 0.0, 1.0, 1.0], rot: 0.0, flip_h: false, flip_v: false, geom: Geom::Preset(geom.into(), Vec::new()), fill: None, line: None, line_w: 0.0, image: None, text: Vec::new(), insets: [0.0; 4], v_align: VAlign::Top, fit_text: false, no_wrap: false, text_rot: 0.0, warp: None, effects: ShapeEffects::default() };
    let gradient = LinearGradient { angle: 0.0, stops: vec![(0.0, 0xFF00_00FF), (1.0, 0x0000_FFFF)] };
    part.effects.gradient_path = Some(path);
    let contours = part_paths(&part, 160.0, 90.0).remove(0);
    let inside = |c: &Vec<[f32; 2]>| (0..c.len()).filter(|&i| { let (a, b) = (c[i], c[(i + 1) % c.len()]); (a[1] > y) != (b[1] > y) && x < a[0] + (y - a[1]) / (b[1] - a[1]) * (b[0] - a[0]) }).count();
    let on = compound_strips(&part, &contours, &gradient, 160.0, 90.0).into_iter().filter(|(cut, _)| cut.iter().map(inside).sum::<usize>() % 2 == 1).last();
    on.map_or([0; 3], |(_, c)| [(c >> 24) as u8, (c >> 16) as u8, (c >> 8) as u8])
}

#[test]
fn the_colours_go_outwards() {
    let share = |c: [u8; 3]| c[2] as f32 / 255.0;
    let near = |a: f32, b: f32| (a - b).abs() < 0.03;
    // Half way to a corner, straight up and across.
    assert!(near(share(at("rect", GradientPath::Circle, 120.0, 67.0)), 0.5));
    assert!(near(share(at("rect", GradientPath::Circle, 80.0, 2.0)), 43.0 / 91.8));
    assert!(near(share(at("rect", GradientPath::Box([0.5; 2]), 80.0, 2.0)), 43.0 / 45.0));
    assert!(near(share(at("rect", GradientPath::Box([0.0; 2]), 80.0, 10.0)), 0.5));
    // An ellipse's own outline is all blue.
    assert!(near(share(at("ellipse", GradientPath::Shape([0.5; 2]), 157.0, 45.0)), 77.0 / 80.0));
    assert!(near(share(at("ellipse", GradientPath::Circle, 157.0, 45.0)), 77.0 / 91.8));
}
