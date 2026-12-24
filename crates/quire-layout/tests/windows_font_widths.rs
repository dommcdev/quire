//! Text in fonts Word has and Linux rarely does has their own widths, whatever stands in for them.
use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

/// The width and line height of `text` at 20 points.
fn measure(font: &str, bold: bool, italic: bool, text: &str) -> (f32, f32) {
    let props = CharProps { fonts: Fonts::all(font), size: Some(40), bold: Some(bold), italic: Some(italic), ..Default::default() };
    let mut d = Document::default();
    let mut p = Paragraph::new(text, Arc::new(props));
    p.props.line = Some(LineSpacing::Multiple(1.0));
    d.body = vec![Block::para(p)];
    let l = Engine::new().layout(&d);
    l.pages[0].items.iter().find_map(|i| match i {
        Item::Para(p) => Some((p.layout.lines[0].right - p.layout.lines[0].left, p.layout.lines[0].height)),
        _ => None,
    }).unwrap()
}

#[test]
fn windows_fonts_have_their_own_widths() {
    // Five digits at 20 points, with the widths of the fonts Word puts in its PDFs.
    for (font, bold, want) in [("Corbel", true, 48.78), ("Candara", false, 48.58), ("Constantia", false, 45.65)] {
        let (w, _) = measure(font, bold, false, "33333");
        assert!((w - want).abs() < 0.1, "{font}: {w} {want}");
    }
}

#[test]
fn bold_aptos_is_the_regular_face_emboldened() {
    assert_eq!(measure("Aptos", false, false, "Testers").0, measure("Aptos", true, false, "Testers").0);
}
