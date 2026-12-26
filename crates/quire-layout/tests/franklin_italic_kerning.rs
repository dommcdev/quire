use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

#[test]
fn franklin_medium_uses_italic_pairs_even_with_synthetic_bold() {
    // First T to final Y in Word's mode 15 PDF at 16 pt.
    let text = "To Vo WA Yo AW Fa LT Ta LY";
    let mut engine = Engine::new();
    for (bold, italic, expected) in [
        (false, false, 179.789),
        (true, false, 180.157),
        (false, true, 177.794),
        (true, true, 178.066),
    ] {
        let props = CharProps {
            fonts: Fonts::all("Franklin Gothic Medium"),
            size: Some(32),
            bold: Some(bold),
            italic: Some(italic),
            kern: Some(2),
            ..Default::default()
        };
        let mut doc = Document::default();
        doc.body = vec![Block::para(Paragraph::new(text, Arc::new(props)))];
        let layout = engine.layout(&doc);
        let Item::Para(p) = &layout.pages[0].items[0] else {
            panic!()
        };
        let distance = p.layout.xs[text.len() - 1] - p.layout.xs[0];
        assert!(
            (distance - expected).abs() < 0.3,
            "bold={bold} italic={italic}: {distance}"
        );
    }
}
