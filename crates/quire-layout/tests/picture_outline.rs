use quire_layout::geom::picture_outline;
use quire_model::{ImageAdjust, LineDash, PictureOutline};

/// Measured in Word: a 6 pt line stands just outside the picture, its middle 3 pt from the edge,
/// and turns with it.
#[test]
fn a_pictures_line_stands_around_it() {
    let outline = PictureOutline { color: 0xFF0000FF, width: 6.0, dash: LineDash::Solid };
    let corners = |rot: f32, want: [[f32; 2]; 4]| {
        let adjust = ImageAdjust { outline: Some(outline), rot, ..Default::default() };
        let (_, lines, closed) = picture_outline(&adjust, 10.0, 20.0, 60.0, 40.0).unwrap();
        assert!(closed && lines.len() == 1);
        for c in want {
            assert!(lines[0].iter().any(|p| (p[0] - c[0]).abs() < 0.01 && (p[1] - c[1]).abs() < 0.01), "{c:?} in {lines:?}");
        }
    };
    corners(0.0, [[7.0, 17.0], [73.0, 17.0], [73.0, 63.0], [7.0, 63.0]]);
    corners(90.0, [[17.0, 7.0], [63.0, 7.0], [63.0, 73.0], [17.0, 73.0]]);
    assert!(picture_outline(&ImageAdjust::default(), 10.0, 20.0, 60.0, 40.0).is_none());
}
