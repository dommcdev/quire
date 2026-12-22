use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

#[test]
fn lowering_large_text_reduces_ascent() {
    let mut doc = Document::default();
    let styles = Arc::make_mut(&mut doc.styles);
    styles.default_chars.fonts = Fonts::all("Arial");
    styles.default_chars.size = Some(24);
    styles.default_para.line = Some(LineSpacing::Multiple(1.0));
    doc.styles_changed();
    let mut p = Paragraph::new("Small ", Arc::default());
    p.insert_str(
        p.len(),
        "Large",
        &Arc::new(CharProps {
            size: Some(96),
            position: Some(-24),
            ..Default::default()
        }),
    );
    doc.body = vec![Block::para(p)];
    let layout = Engine::new().layout(&doc);
    let line = layout.pages[0]
        .items
        .iter()
        .find_map(|item| match item {
            Item::Para(p) => p.layout.lines.first(),
            _ => None,
        })
        .unwrap();
    // Word: lowering 48pt Arial by 12pt moves the baseline from 45 to
    // 33pt below the line top, without changing the next line's position.
    assert!((line.baseline - 33.0).abs() < 0.1, "{}", line.baseline);
    assert!((line.height - 55.2).abs() < 0.1, "{}", line.height);
}
