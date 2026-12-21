use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

#[test]
fn exact_frame_border_spans_full_height() {
    let mut p = Paragraph::new("Box", Arc::default());
    p.props.extra =
        Some(r#"<w:framePr w:w="2268" w:h="2268" w:hRule="exact" w:yAlign="bottom"/>"#.into());
    let side = Some(Border::single(4, Rgb::BLACK));
    p.props.borders = Some(Borders {
        left: side,
        right: side,
        top: side,
        bottom: side,
        ..Default::default()
    });
    let mut doc = Document::default();
    doc.body = vec![Block::para(p)];
    let layout = Engine::new().layout(&doc);
    let sides = layout.pages[0].items.iter().filter(
        |it| matches!(it, Item::Line { w, h, .. } if *w < 1.0 && (*h - 113.4).abs() < 0.01),
    );
    assert_eq!(sides.count(), 2);
}
