//! Letters are kerned across a change of color, underline or height, but not of slant, size or
//! spacing. Measured in Word: "AVA" in Times New Roman at 40 points, with V in another run.
use std::sync::Arc;

use quire_layout::{Engine, Item};
use quire_model::*;

fn widths(change: fn(&mut CharProps)) -> [f32; 2] {
    let plain = CharProps { fonts: Fonts::all("Times New Roman"), size: Some(80), kern: Some(2), ..Default::default() };
    let mut other = plain.clone();
    change(&mut other);
    let (plain, other) = (Arc::new(plain), Arc::new(other));
    let mut p = Paragraph::new("AVA", plain.clone());
    p.runs = vec![Run { end: 1, props: plain.clone() }, Run { end: 2, props: other }, Run { end: 3, props: plain }];
    let mut d = Document::default();
    d.body = vec![Block::para(p)];
    let l = Engine::new().layout(&d);
    let Item::Para(p) = l.pages[0].items.iter().find(|i| matches!(i, Item::Para(_))).unwrap() else { unreachable!() };
    [p.layout.advs[0], p.layout.advs[1]]
}

#[test]
fn a_change_that_keeps_the_letters_keeps_their_kerning() {
    let near = |a: [f32; 2], b: [f32; 2]| assert!((a[0] - b[0]).abs() < 0.1 && (a[1] - b[1]).abs() < 0.15, "{a:?} {b:?}");
    near(widths(|_| {}), [23.8, 23.8]);
    near(widths(|c| c.color = Some(Color::Rgb(Rgb(0xFF0000)))), [23.8, 23.8]);
    near(widths(|c| c.underline = Some(Underline::Single)), [23.8, 23.8]);
    near(widths(|c| c.position = Some(4)), [23.8, 23.8]);
    near(widths(|c| c.italic = Some(true)), [28.8, 24.4]);
    near(widths(|c| c.size = Some(72)), [28.8, 26.0]);
    near(widths(|c| c.spacing = Some(20)), [28.9, 29.8]);
}
