//! Preset line dashes in line widths, measured in Word on 3pt lines: a `sysDot` line repeats every
//! 6pt, `dot` every 12pt, `dash` every 21pt, `lgDashDotDot` every 57pt.

use quire_layout::geom::dash_polyline;
use quire_model::LineDash;

#[test]
fn dashes_repeat_as_in_word() {
    for (dash, lengths, period) in [
        (LineDash::SysDot, &[3.0][..], 6.0),
        (LineDash::SysDash, &[9.0], 12.0),
        (LineDash::SysDashDotDot, &[9.0, 3.0, 3.0], 24.0),
        (LineDash::Dot, &[3.0], 12.0),
        (LineDash::Dash, &[12.0], 21.0),
        (LineDash::DashDot, &[12.0, 3.0], 33.0),
        (LineDash::LongDashDotDot, &[24.0, 3.0, 3.0], 57.0),
    ] {
        let segs = dash_polyline(&[[0.0, 0.0], [300.0, 0.0]], false, dash, 3.0);
        for (i, want) in lengths.iter().enumerate() {
            let got = segs[i].last().unwrap()[0] - segs[i][0][0];
            assert!((got - want).abs() < 0.01, "{dash:?}: dash {i} is {got}, not {want}");
        }
        let got = segs[lengths.len()][0][0];
        assert!((got - period).abs() < 0.01, "{dash:?} repeats after {got}, not {period}");
    }
}
