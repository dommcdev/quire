use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

#[test]
fn cambria_tie_bars_keep_base_advance() {
    // Word: 5.41–5.42 pt at 9 pt in compatibility modes 11, 12, 14 and 15.
    let props = Arc::new(CharProps {
        fonts: Fonts::all("Cambria"),
        size: Some(18),
        ..Default::default()
    });
    let mut engine = Engine::new();
    for text in ["tʃ", "t\u{361}ʃ", "t\u{35c}ʃ"] {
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
        assert!((width - 5.42).abs() < 0.1, "{text}: {width}");
    }
}
