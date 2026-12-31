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
    p.runs = vec![Run::new(1, plain.clone()), Run::new(2, other), Run::new(3, plain)];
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

#[test]
fn an_automatic_hyphen_replaces_the_kerning_pair_in_mode_15() {
    // Word's 49pt Calibri "office" probe puts the hyphen after "of" 14.541pt
    // from the f in mode 11, and 13.660pt in mode 15 (121 and 114 dots).
    for (mode, dots) in [(11, 121), (15, 114)] {
        let props = CharProps {
            fonts: Fonts::all("Calibri"),
            size: Some(98),
            kern: Some(2),
            lang: Some("en-US".into()),
            ..Default::default()
        };
        let mut doc = Document::default();
        let settings = Arc::make_mut(&mut doc.settings);
        settings.compat_mode = mode;
        settings.auto_hyphenation = true;
        let mut paragraph = Paragraph::new("office", Arc::new(props));
        paragraph.props.indent_right = Some(9360 - 1190);
        doc.body = vec![Block::para(paragraph)];
        let layout = Engine::new().layout(&doc);
        let pp = layout.pages[0]
            .items
            .iter()
            .find_map(|i| if let Item::Para(p) = i { Some(p) } else { None })
            .unwrap();
        assert!(pp.layout.lines[0].hyphen, "mode {mode}, bytes {:?}, width {}", pp.layout.lines[0].bytes, pp.layout.width);
        let glyphs = &pp.layout.printed(0).glyphs;
        assert_eq!(glyphs.len(), 3);
        assert_eq!(glyphs[2].x - glyphs[1].x, dots, "mode {mode}");
    }
}
