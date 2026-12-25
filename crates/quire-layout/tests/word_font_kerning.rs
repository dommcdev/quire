use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

#[test]
fn word_kerning_by_face() {
    // Distance from W to the final period in Word's PDF, 11 pt, compatibility mode 15.
    let mut engine = Engine::new();
    for (font, bold, italic, kern, expected) in [
        ("Segoe UI", false, false, 2, 141.687),
        ("Segoe UI", false, true, 2, 143.973),
        ("Segoe UI", true, false, 2, 153.566),
        ("Segoe UI", true, true, 2, 157.276),
        ("Segoe UI", false, false, 0, 146.843),
        ("Candara", false, false, 2, 135.350),
        ("Corbel", false, false, 2, 133.893),
        ("Palatino Linotype", false, false, 2, 149.482),
        ("Garamond", true, true, 2, 145.176),
        ("Franklin Gothic Medium", false, false, 2, 139.722),
        ("Verdana", false, false, 2, 163.182),
        ("Trebuchet MS", false, false, 2, 138.949),
    ] {
        let props = CharProps {
            fonts: Fonts::all(font),
            size: Some(22),
            bold: Some(bold),
            italic: Some(italic),
            kern: Some(kern),
            ..Default::default()
        };
        let mut doc = Document::default();
        doc.body = vec![Block::para(Paragraph::new(
            "WAVE office Test AVATAR 123.",
            Arc::new(props),
        ))];
        let layout = engine.layout(&doc);
        let Item::Para(p) = &layout.pages[0].items[0] else {
            panic!()
        };
        let x = p.layout.xs[27] - p.layout.xs[0];
        assert!(
            (x - expected).abs() < 0.25,
            "{font} bold={bold} italic={italic} kern={kern}: {x}"
        );
    }
}
