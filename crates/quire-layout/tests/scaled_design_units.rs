use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

#[test]
fn word_rounds_tracking_before_adding_it_to_each_advance() {
    let mut engine = Engine::new();
    // In twips the unrounded sums are 3108.957 and 3994.031 respectively.
    for (name, size, spacing, text, width, lines) in [
        (
            "Times New Roman",
            22,
            12,
            "nfjetc dnnrnc mmcpah coaalr Z",
            3109,
            2,
        ),
        ("Arial", 32, -7, "rfbmme opshap dclmjf ifdjbt Z", 3994, 1),
    ] {
        let props = CharProps {
            fonts: Fonts::all(name),
            size: Some(size),
            spacing: Some(spacing),
            ..Default::default()
        };
        let mut p = Paragraph::new(text, Arc::new(props));
        p.props.indent_right = Some(9360 - width);
        let mut doc = Document {
            body: vec![Block::para(p)],
            ..Default::default()
        };
        Arc::make_mut(&mut doc.settings).compat_mode = 15;
        let layout = engine.layout(&doc);
        let Item::Para(p) = &layout.pages[0].items[0] else {
            panic!()
        };
        assert_eq!(p.layout.lines.len(), lines, "{name} {spacing}");
    }
}

#[test]
fn scaled_latin_wraps_at_the_measured_word_threshold() {
    let mut engine = Engine::new();
    // Minimum width in twips for sixteen n's followed by a space and Z,
    // measured in Word at 11 pt, with the adjacent narrower width checked.
    for (name, scale, cut) in [
        ("Arial", 90, 1936),
        ("Arial", 150, 3231),
        ("Times New Roman", 90, 1752),
        ("Times New Roman", 150, 2923),
    ] {
        for width in [cut - 1, cut] {
            let props = CharProps {
                fonts: Fonts::all(name),
                size: Some(22),
                scale: Some(scale),
                ..Default::default()
            };
            let mut p = Paragraph::new("nnnnnnnnnnnnnnnn Z", Arc::new(props));
            p.props.indent_right = Some(9360 - width);
            let mut doc = Document {
                body: vec![Block::para(p)],
                ..Default::default()
            };
            Arc::make_mut(&mut doc.settings).compat_mode = 15;
            let layout = engine.layout(&doc);
            let Item::Para(p) = &layout.pages[0].items[0] else {
                panic!()
            };
            assert_eq!(
                p.layout.lines.len(),
                if width == cut { 1 } else { 2 },
                "{name} {scale}% at {width}"
            );
        }
    }
}
