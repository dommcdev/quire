//! Symbols the text's font lacks, which Word draws from Segoe UI Symbol. Measured in Word.
use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

/// The width of `text`, and the height of its line, at 20pt.
fn size(text: &str, font: &str) -> (f32, f32) {
    let props = CharProps { fonts: Fonts::all(font), size: Some(40), ..Default::default() };
    let mut p = Paragraph::new(text, Arc::new(props));
    p.props = ParaProps { line: Some(LineSpacing::Multiple(1.0)), space_before: Some(0), space_after: Some(0), ..Default::default() };
    let d = Document { body: vec![Block::para(p)], ..Default::default() };
    let l = Engine::new().layout(&d);
    let Item::Para(p) = &l.pages[0].items[0] else { panic!() };
    let line = &p.layout.lines[0];
    (line.right - line.left, line.ascent + line.descent)
}

#[test]
fn symbols_have_segoe_ui_symbols_size() {
    for font in ["Arial", "Times New Roman", "Verdana", "Arial Unicode MS"] {
        for (symbol, width) in [("☐", 17.2), ("★", 16.7), ("✓", 15.0)] {
            let (w, h) = size(symbol, font);
            assert!((w - width).abs() < 0.1 && (h - 26.6).abs() < 0.1, "{symbol} in {font}: {w} {h}");
        }
        assert!(size("x●→", font).1 < 25.0, "{font}");
    }
}

#[test]
fn fonts_with_symbols_of_their_own_keep_them() {
    for font in ["MS Gothic", "Wingdings", "Aptos"] {
        assert!((size("☐", font).0 - 17.2).abs() > 0.1, "{font}");
    }
}
