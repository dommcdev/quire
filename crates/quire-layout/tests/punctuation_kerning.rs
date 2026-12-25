//! Neighbouring full-width punctuation only closes up in kerned text (measured in Word in modes 11, 14
//! and 15 with SimSun and MS Mincho, whatever `w:characterSpacingControl`).
use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

/// How wide 中》、中 is at 16pt, its halves kerned from these sizes, in a document whose own font for
/// East Asian text is `own`.
fn width(kern: [Option<u16>; 2], own: &str, no_kerning: bool) -> f32 {
    let mut doc = Document::default();
    Arc::make_mut(&mut doc.settings).no_punctuation_kerning = no_kerning;
    Arc::make_mut(&mut doc.styles).default_chars.fonts.east_asia = Fonts::all(own).east_asia;
    let props = |kern| Arc::new(CharProps { fonts: Fonts::all("SimSun"), size: Some(32), kern, ..Default::default() });
    let mut p = Paragraph::new("中》、中", props(kern[0]));
    p.runs = vec![Run { end: 6, props: props(kern[0]) }, Run { end: 12, props: props(kern[1]) }];
    doc.body = vec![Block::para(p)];
    let l = Engine::new().layout(&doc);
    let line = l.pages[0].items.iter().find_map(|i| if let Item::Para(p) = i { Some(p.layout.clone()) } else { None }).unwrap();
    line.xs[3] + 16.0
}

#[test]
fn only_kerned_punctuation_closes_up() {
    for (kern, points) in [(None, 64.0), (Some(0), 64.0), (Some(2), 56.0), (Some(32), 56.0), (Some(33), 64.0)] {
        assert!((width([kern; 2], "SimSun", false) - points).abs() < 0.06, "{kern:?}");
    }
    // Both marks have to be, and the document may keep them apart or not be an East Asian one.
    assert!((width([Some(2), Some(0)], "SimSun", false) - 64.0).abs() < 0.06);
    assert!((width([Some(0), Some(2)], "SimSun", false) - 64.0).abs() < 0.06);
    assert!((width([Some(2); 2], "SimSun", true) - 64.0).abs() < 0.06);
    assert!((width([Some(2); 2], "Times New Roman", false) - 64.0).abs() < 0.06);
}
