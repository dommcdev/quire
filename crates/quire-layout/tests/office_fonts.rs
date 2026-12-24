//! Fonts of Office that aren't installed have their own letter widths and line heights. Measured in
//! Word.
use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

/// The width of `text` at 100 points, and its line's height.
fn size(font: &str, text: &str, bold: bool) -> (f32, f32) {
    let run = CharProps { fonts: Fonts::all(font), size: Some(200), bold: Some(bold), ..Default::default() };
    let mut p = Paragraph::new(text, Arc::new(run));
    p.props.line = Some(LineSpacing::Multiple(1.0));
    let l = Engine::new().layout(&Document { body: vec![Block::para(p)], ..Default::default() });
    let line = l.pages[0].items.iter().find_map(|i| if let Item::Para(p) = i { Some(p.layout.lines[0].clone()) } else { None }).unwrap();
    (line.right - line.left, line.height)
}

#[test]
fn office_fonts_have_their_own_metrics() {
    // Harlow Solid Italic, Agency FB and its bold, whose letters differ in width.
    for (font, bold, width, height) in [("Harlow Solid Italic", false, 137.4, 126.3), ("Agency FB", false, 77.3, 118.5), ("Agency FB", true, 85.5, 118.5)] {
        let (w, h) = size(font, "Hx", bold);
        assert!((w - width).abs() < 0.3 && (h - height).abs() < 0.3, "{font} {bold}: {w} {h}");
    }
}

/// Fonts Word downloads, by name or as the font table's alternative for a missing one.
#[test]
fn downloaded_fonts_are_alternatives_too() {
    for (font, bold, width, height) in [("Arial Nova", false, 118.85, 120.95), ("Arial Nova Light", false, 116.85, 120.95), ("Gill Sans Nova Light", false, 117.82, 130.18), ("Rockwell Nova", true, 141.94, 131.79)] {
        let (w, h) = size(font, "Hx", bold);
        assert!((w - width).abs() < 0.3 && (h - height).abs() < 0.3, "{font} {bold}: {w} {h}");
    }
    let run = CharProps { fonts: Fonts::all("Zzq Missing"), size: Some(200), ..Default::default() };
    let doc = Document { body: vec![Block::para(Paragraph::new("Hx", Arc::new(run)))], font_alts: Arc::new(vec![("Zzq Missing".into(), "Arial Nova Light".into())]), ..Default::default() };
    let l = Engine::new().layout(&doc);
    let Item::Para(p) = &l.pages[0].items[0] else { panic!() };
    assert!((p.layout.lines[0].right - p.layout.lines[0].left - 116.85).abs() < 0.3);
}
