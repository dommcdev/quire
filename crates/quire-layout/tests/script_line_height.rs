use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

#[test]
fn superscript_keeps_full_size_descent() {
    let mut doc = Document::default();
    let styles = Arc::make_mut(&mut doc.styles);
    styles.default_chars.fonts = Fonts::all("Arial");
    styles.default_chars.size = Some(24);
    styles.default_para.line = Some(LineSpacing::Multiple(1.0));
    doc.styles_changed();
    doc.body = vec![Block::para(Paragraph::new(
        "Test",
        Arc::new(CharProps {
            size: Some(48),
            vert_align: Some(VertAlign::Super),
            ..Default::default()
        }),
    ))];
    let layout = Engine::new().layout(&doc);
    let para = layout.pages[0]
        .items
        .iter()
        .find_map(|item| match item {
            Item::Para(p) => Some(p),
            _ => None,
        })
        .unwrap();
    // Word leaves 5.06pt below the baseline for 24pt Arial superscript.
    let descent = para.layout.lines[0].descent;
    assert!((descent - 5.06).abs() < 0.1, "{descent}");
}
