use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

#[test]
fn framed_shape_keeps_absolute_page_offsets() {
    let mut p = Paragraph::new("", Arc::default());
    p.props.extra = Some(r#"<w:framePr w:w="1234" w:h="245" w:vAnchor="page" w:hAnchor="page" w:x="4039" w:y="6158"/>"#.into());
    let drawing = Drawing {
        cx: units::pt_to_emu(69.1),
        cy: units::pt_to_emu(14.4),
        anchor: Some(Anchor {
            rel_x: AnchorRel::Page,
            rel_y: AnchorRel::Page,
            x: units::pt_to_emu(222.25),
            y: units::pt_to_emu(227.05),
            ..Default::default()
        }),
        parts: Vec::new(),
        chart_data: None,
        pad: [0.0; 4],
        source_xml: "".into(),
    };
    p.insert_object(0, Inline::Shape(Arc::new(drawing)), &Arc::default());
    let mut doc = Document::default();
    doc.body = vec![Block::para(p)];
    let layout = Engine::new().layout(&doc);
    let (x, y) = layout.pages[0]
        .items
        .iter()
        .find_map(|i| match i {
            Item::Shape { x, y, .. } => Some((*x, *y)),
            _ => None,
        })
        .unwrap();
    assert!(
        (x - 222.25).abs() < 0.01 && (y - 227.05).abs() < 0.01,
        "{x}, {y}"
    );
}
