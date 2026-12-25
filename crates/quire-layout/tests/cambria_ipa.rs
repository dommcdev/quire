use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

#[test]
fn cambria_ipa_advances_match_word() {
    // Word at 9 pt in modes 11, 12, 14 and 15, both in body text and in a table.
    let props = Arc::new(CharProps {
        fonts: Fonts::all("Cambria"),
        size: Some(18),
        ..Default::default()
    });
    let mut engine = Engine::new();
    for (text, expected) in [("ɡɡɡɡ", 19.62), ("ʃʃʃʃ", 9.62)] {
        let doc = Document {
            body: vec![Block::para(Paragraph::new(text, props.clone()))],
            ..Default::default()
        };
        let layout = engine.layout(&doc);
        let Item::Para(p) = &layout.pages[0].items[0] else {
            panic!()
        };
        let line = &p.layout.lines[0];
        let width = line.right - line.left;
        assert!((width - expected).abs() < 0.15, "{text}: {width}");
    }
}
