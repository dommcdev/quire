use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

#[test]
fn greek_and_cyrillic_line_height_follows_the_face_word_used() {
    // Baseline distances in Word between identical 24 pt paragraphs, mode 15.
    let mut engine = Engine::new();
    for (family, text, expected) in [
        ("Abel", "ΑβΓηΖ", 28.08),
        ("Abel", "ЖдЁщЯ", 28.08),
        ("Abel", "HΑβЖдH", 30.60),
        ("Baguet Script", "HΑβЖдH", 29.04),
        ("Abril Fatface", "ΔΩμπH", 32.40),
    ] {
        let props = Arc::new(CharProps {
            fonts: Fonts::all(family),
            size: Some(48),
            ..Default::default()
        });
        let mut p = Paragraph::new(text, props);
        p.props.line = Some(LineSpacing::Multiple(1.0));
        let doc = Document {
            body: vec![Block::para(p); 2],
            ..Default::default()
        };
        let layout = engine.layout(&doc);
        let baselines: Vec<_> = layout.pages[0]
            .items
            .iter()
            .filter_map(|item| match item {
                Item::Para(p) => Some(p.oy + p.layout.lines[0].baseline),
                _ => None,
            })
            .collect();
        let distance = baselines[1] - baselines[0];
        assert!(
            (distance - expected).abs() < 0.15,
            "{family} {text}: {distance}"
        );
    }
}
