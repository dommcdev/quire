//! Lines of a font Word has to embolden or slant itself lack the font's line gap, and fonts for Indic
//! scripts that aren't installed have their own heights and letter widths. Measured in Word.
use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

/// The width of "Hx" at 100 points, and its line's height.
fn size(font: &str, bold: bool, italic: bool) -> (f32, f32) {
    let run = CharProps { fonts: Fonts::all(font), size: Some(200), bold: Some(bold), italic: Some(italic), ..Default::default() };
    let mut p = Paragraph::new("Hx", Arc::new(run));
    p.props.line = Some(LineSpacing::Multiple(1.0));
    let l = Engine::new().layout(&Document { body: vec![Block::para(p)], ..Default::default() });
    let line = l.pages[0].items.iter().find_map(|i| if let Item::Para(p) = i { Some(p.layout.lines[0].clone()) } else { None }).unwrap();
    (line.right - line.left, line.height)
}

#[test]
fn synthesized_faces_have_no_line_gap() {
    for (font, regular, slanted) in [("Algerian", 132.0, 111.3), ("Forte", 135.7, 109.4), ("Bauhaus 93", 145.9, 113.4)] {
        let near = |bold, italic, height: f32| assert!((size(font, bold, italic).1 - height).abs() < 0.8, "{font} {bold} {italic}: {:?}", size(font, bold, italic));
        near(false, false, regular);
        near(true, false, slanted);
        near(false, true, slanted);
    }
}

#[test]
fn fonts_for_indic_scripts_have_their_own_metrics() {
    for (font, height) in [("Mangal", 167.7), ("Kokila", 115.4), ("Vijaya", 100.7), ("Kalinga", 148.4)] {
        let (w, h) = size(font, false, false);
        assert!((h - height).abs() < 0.8, "{font}: {w} {h}");
    }
    assert!(size("Kokila", false, false).0 < size("Mangal", false, false).0 * 0.75);
}
