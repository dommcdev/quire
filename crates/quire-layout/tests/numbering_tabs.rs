use std::sync::Arc;

use quire_layout::{Engine, Item};
use quire_model::*;

#[test]
fn direct_doc_tab_can_bypass_the_hanging_indent() {
    // Word puts item 5's text one 36 pt tab beyond its marker, despite
    // the 18 pt hanging indent (legacy DOC, mode 11).
    let mut doc = Document::default();
    let settings = Arc::make_mut(&mut doc.settings);
    settings.compat_mode = 11;
    settings.default_tab = 720;
    settings.no_indent_number_tab = true;
    Arc::make_mut(&mut doc.preserved).format = SourceFormat::Doc;

    let mut level = numbering::Level::new(0, NumFormat::Decimal, "%1", 1800, 360);
    level.start = 5;
    let num_id = Arc::make_mut(&mut doc.numbering).add_levels(vec![level]);
    let style = Arc::new(CharProps {
        fonts: Fonts::all("Times New Roman"),
        size: Some(24),
        ..Default::default()
    });
    let mut paragraph = Paragraph::new("Item", style);
    paragraph.props.numbering = Some(Some(NumRef { num_id, level: 0 }));
    paragraph.props.tabs = Some(Arc::from([1440, 2160].map(|pos| TabStop {
        pos,
        align: TabAlign::Left,
        leader: TabLeader::None,
    })));
    doc.body.push(Block::para(paragraph));

    let layout = Engine::new().layout(&doc);
    let label = layout.pages[0]
        .items
        .iter()
        .find_map(|item| match item {
            Item::Para(p) => p.layout.label.as_ref().map(|(label, _)| label),
            _ => None,
        })
        .unwrap();
    assert_eq!(&*label.text, "5");
    assert!(
        (label.span - 36.0).abs() < 0.006,
        "label span {}",
        label.span
    );
}
