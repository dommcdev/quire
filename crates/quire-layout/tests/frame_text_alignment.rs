use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

#[test]
fn text_anchor_bottom_offsets_the_next_line() {
    let mut p = Paragraph::new("Box", Arc::default());
    p.props.extra = Some(
        r#"<w:framePr w:w="2000" w:h="2268" w:hRule="exact" w:vAnchor="text" w:yAlign="bottom"/>"#
            .into(),
    );
    let mut doc = Document::default();
    doc.body = vec![
        Block::para(p),
        Block::para(Paragraph::new("After", Arc::default())),
    ];
    let layout = Engine::new().layout(&doc);
    let mut ys = layout.pages[0].items.iter().filter_map(|item| match item {
        Item::Para(p) => Some(p.top()),
        _ => None,
    });
    // Word PDF text tops: 71.432 and 72.032 pt with a 113.4 pt frame.
    assert!((ys.next().unwrap() - ys.next().unwrap() + 0.6).abs() < 0.01);
}
