//! The box a shape's picture fills when the shape is turned: the shape's own, turned with it, or for
//! an upright picture the one around it (measured in Word).

use quire_layout::geom::picture_frame;
use quire_model::*;

#[test]
fn upright_pictures_fill_the_box_around_a_turned_shape() {
    let mut part = ShapePart {
        rect: [0.0, 0.0, 1.0, 1.0], rot: 30.0, flip_h: false, flip_v: false, geom: Geom::Preset("rect".into(), Vec::new()),
        fill: None, line: None, line_w: 0.0, image: None, text: Vec::new(), insets: [0.0; 4], v_align: VAlign::Top,
        fit_text: false, no_wrap: false, text_rot: 0.0, warp: None, effects: ShapeEffects::default(),
    };
    assert_eq!(picture_frame(&part, 200.0, 120.0), ([0.0, 0.0, 200.0, 120.0], (30.0, false, false)));
    part.effects.picture.upright = true;
    let (frame, turn) = picture_frame(&part, 200.0, 120.0);
    for (got, word) in frame.iter().zip([-16.6, -41.96, 233.2, 203.92]) {
        assert!((got - word).abs() < 0.05, "{frame:?}");
    }
    assert_eq!(turn, (0.0, false, false));
}
