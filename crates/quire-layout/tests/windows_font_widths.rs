//! Fonts of Windows and ones Word downloads that aren't installed have their own letter widths and
//! line heights. Measured in Word.
use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

/// The width of `text` at 100 points, and its line's height.
fn size(font: &str, text: &str, bold: bool, italic: bool) -> (f32, f32) {
    let run = CharProps { fonts: Fonts::all(font), size: Some(200), bold: Some(bold), italic: Some(italic), ..Default::default() };
    let mut p = Paragraph::new(text, Arc::new(run));
    p.props.line = Some(LineSpacing::Multiple(1.0));
    let l = Engine::new().layout(&Document { body: vec![Block::para(p)], ..Default::default() });
    let line = l.pages[0].items.iter().find_map(|i| if let Item::Para(p) = i { Some(p.layout.lines[0].clone()) } else { None }).unwrap();
    (line.right - line.left, line.height)
}

#[test]
fn windows_fonts_have_their_own_metrics() {
    // (Microsoft PhagsPa has no italics: slanted letters keep their widths.)
    for (font, bold, italic, width, height) in
        [("Microsoft PhagsPa", false, false, 107.5, 127.9), ("Microsoft PhagsPa", false, true, 107.5, 127.9), ("Microsoft PhagsPa", true, false, 114.3, 127.9), ("Impact", false, false, 102.7, 122.0)]
    {
        let (w, h) = size(font, "an", bold, italic);
        assert!((w - width).abs() < 0.3 && (h - height).abs() < 0.3, "{font} {bold} {italic}: {w} {h}");
    }
}
