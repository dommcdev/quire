//! A line's own dashes and gaps are in its widths, however thin it is, and a box's dashes go round
//! from its bottom left corner along the bottom. Measured in Word.

use quire_layout::geom::outline_dashes;
use quire_model::*;

fn own(dashes: &[f32]) -> ShapeEffects {
    ShapeEffects { dashes: Some(dashes.into()), ..Default::default() }
}

fn along(effects: &ShapeEffects, width: f32) -> Vec<(f32, f32)> {
    let segs = outline_dashes(&[[0.0, 0.0], [100.0, 0.0]], false, effects, width).unwrap();
    segs.iter().take(3).map(|s| (s[0][0], s.last().unwrap()[0])).collect()
}

fn close(got: &[(f32, f32)], want: &[(f32, f32)]) {
    assert!(got.len() == want.len() && got.iter().zip(want).all(|(g, w)| (g.0 - w.0).abs() < 0.01 && (g.1 - w.1).abs() < 0.01), "{got:?}, not {want:?}");
}

#[test]
fn a_lines_own_dashes_are_in_its_widths() {
    close(&along(&own(&[8.0, 3.0, 1.0, 3.0]), 2.0), &[(0.0, 16.0), (22.0, 24.0), (30.0, 46.0)]);
    close(&along(&own(&[3.0, 1.0]), 0.25), &[(0.0, 0.75), (1.0, 1.75), (2.0, 2.75)]);
    assert_eq!(outline_dashes(&[[0.0, 0.0], [100.0, 0.0]], false, &ShapeEffects::default(), 2.0), None);
}

#[test]
fn a_boxs_dashes_start_at_its_bottom_left() {
    let boxed = [[10.0, 20.0], [110.0, 20.0], [110.0, 70.0], [10.0, 70.0]];
    for effects in [own(&[4.0, 3.0]), ShapeEffects { line_dash: LineDash::Dash, ..Default::default() }] {
        let segs = outline_dashes(&boxed, true, &effects, 1.0).unwrap();
        assert_eq!((segs[0][0], segs[0][1]), ([10.0, 70.0], [14.0, 70.0]));
        // Round the corner and up the right side.
        let up = segs.iter().find(|s| s[0][0] > 109.9 && s[0][1] < 69.9).unwrap();
        assert!(up.last().unwrap()[1] < up[0][1]);
    }
}
