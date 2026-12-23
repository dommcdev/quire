//! A DrawingML shadow turns with its shape and a VML one doesn't (measured in Word).
use quire_layout::halo::shadow_paths;
use quire_model::{Geom, ShapePart, ShapeShadow, VAlign};

#[test]
fn only_a_shadow_that_turns_goes_with_the_shape() {
    let corner = |rot: f32, flip_h: bool, turns: bool| {
        let part = ShapePart { rect: [0.0, 0.0, 1.0, 1.0], fill: Some(0xFFFF00FF), rot, flip_h, flip_v: false,
            geom: Geom::Preset("rect".into(), Vec::new()), line: None, line_w: 0.0, image: None, text: Vec::new(), insets: [0.0; 4], v_align: VAlign::Top,
            fit_text: false, no_wrap: false, text_rot: 0.0, warp: None, effects: Default::default() };
        let s = ShapeShadow { turns, ..ShapeShadow::new(6.0, 0.0, 0xFF0000FF) };
        let least = |p: Vec<Vec<quire_layout::geom::Contour>>| {
            p.iter().flatten().flat_map(|c| &c.points).fold([f32::INFINITY; 2], |m, p| [m[0].min(p[0]), m[1].min(p[1])])
        };
        let (a, b) = (least(quire_layout::geom::part_paths(&part, 60.0, 30.0)), least(shadow_paths(&part, &s, 60.0, 30.0, 1.0)));
        [(b[0] - a[0]).round() as i32, (b[1] - a[1]).round() as i32]
    };
    assert_eq!(corner(90.0, false, true), [0, 6]);
    assert_eq!(corner(0.0, true, true), [-6, 0]);
    assert_eq!(corner(90.0, true, false), [6, 0]);
}
