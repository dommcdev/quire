use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

#[test]
fn lvl_pstyle_without_style_numpr_does_not_number_paragraphs() {
    let mut doc = Document::default();
    // Link a numbering level to Normal via w:lvl/w:pStyle, while Normal itself has no w:numPr.
    let mut lvl = numbering::Level::new(0, numbering::NumFormat::Decimal, "%1.", 1440, 360);
    lvl.p_style = Some("Normal".into());
    Arc::make_mut(&mut doc.numbering).add_levels(vec![lvl]);

    doc.body = vec![Block::Para(Arc::new(Paragraph::new("PlainNormal", Arc::default())))];

    let layout = Engine::new().layout(&doc);
    let page = &layout.pages[0];
    // Word: no list label is emitted and the paragraph stays at the left margin (72pt),
    // not indented to the level's 1440 twips (72pt extra).
    assert!(!page.items.iter().any(|it| matches!(it, Item::Label { .. })));
    let text_x = page
        .items
        .iter()
        .find_map(|it| match it {
            Item::Para(pp) => Some(pp.x + pp.layout.lines[0].left),
            _ => None,
        })
        .expect("paragraph placed");
    assert!((text_x - 72.0).abs() < 0.2, "expected left margin 72pt, got {text_x}");
}
