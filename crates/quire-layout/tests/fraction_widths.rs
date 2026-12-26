use quire_layout::{Engine, Item};
use quire_model::*;

#[test]
fn uncommon_fractions_keep_the_requested_faces_width() {
    let mut engine = Engine::new();
    let doc = Document::default();
    for (name, width) in [
        ("Arial", 18.0),
        ("Garamond", 18.0),
        ("Cambria", 15.8),
        ("Verdana", 24.0),
        ("Georgia", 24.0),
        ("Trebuchet MS", 12.0),
        ("Courier New", 14.4),
        ("Impact", 18.0),
        ("Times New Roman", 18.0),
    ] {
        let props = CharProps {
            fonts: Fonts::all(name),
            size: Some(48),
            ..Default::default()
        };
        let (style, _) = engine.shaper.draw_style(&doc, None, &props);
        let actual = engine.shaper.measure("⅐⅑", &style);
        assert!((actual - 2.0 * width).abs() < 0.1, "{name}: {actual}");
        let drawn: f32 = engine
            .shaper
            .glyph_runs("⅐⅑", &style)
            .iter()
            .flat_map(|r| r.glyphs.iter())
            .map(|g| g.3)
            .sum();
        assert!(
            (actual - drawn * style.scale_x).abs() < 0.01,
            "{name}: {drawn}"
        );
    }
}

#[test]
fn installed_faces_follow_word_when_their_symbol_coverage_differs() {
    // Start of the run to the last glyph, in Word at 12 pt.
    let mut engine = Engine::new();
    for (name, text, expected) in [
        ("Times New Roman", "⅐⅑⅒⅓⅔⅕⅖", 57.12),
        ("Verdana", "∀∃∇∈∅∩∪≡⇒", 63.0),
    ] {
        let props = CharProps {
            fonts: Fonts::all(name),
            size: Some(24),
            ..Default::default()
        };
        let doc = Document {
            body: vec![Block::para(Paragraph::new(text, props.into()))],
            ..Default::default()
        };
        let layout = engine.layout(&doc);
        let Item::Para(p) = &layout.pages[0].items[0] else {
            panic!()
        };
        let x = p.layout.xs[text.chars().count() - 1] - p.layout.xs[0];
        assert!((x - expected).abs() < 0.4, "{name}: {x}");
    }
}
