use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

#[test]
fn math_fallback_depends_on_the_requested_face() {
    // First character to final period, in Word's PDF at 12 pt, compatibility mode 15.
    let mut engine = Engine::new();
    for (font, text, bold, expected) in [
        ("Garamond", "⅓⅓⅓.", false, 33.476),
        ("Garamond", "⅓⅓⅓.", true, 33.596),
        ("Consolas", "⅓⅓⅓.", false, 19.800),
        ("Tahoma", "⅓⅓⅓.", false, 36.000),
        ("Calibri", "⅓⅓⅓.", false, 24.480),
        ("Consolas", "∀∀∀.", false, 22.680),
        ("Garamond", "∀∃∇∈∅∩∪≡⇒∂∆∑√∞∫≈−≤≥≠.", false, 152.108),
    ] {
        let props = CharProps {
            fonts: Fonts::all(font),
            size: Some(24),
            bold: Some(bold),
            ..Default::default()
        };
        let mut doc = Document::default();
        doc.body = vec![Block::para(Paragraph::new(text, Arc::new(props)))];
        let layout = engine.layout(&doc);
        let Item::Para(p) = &layout.pages[0].items[0] else {
            panic!()
        };
        let x = p.layout.xs[text.chars().count() - 1] - p.layout.xs[0];
        assert!((x - expected).abs() < 0.4, "{font} {text} bold={bold}: {x}");
    }
}
