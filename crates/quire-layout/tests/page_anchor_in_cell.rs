use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

#[test]
fn page_anchor_in_cell_keeps_its_page_coordinates() {
    // Word draws the line from (191.1, 53.6) even when its anchor paragraph is in a table.
    let mut doc = Document::default();
    let mut table = Table::new(2, 2, 6000, Arc::default());
    let mut p = Paragraph::new("", Arc::default());
    let drawing = Drawing {
        cx: units::pt_to_emu(1.0),
        cy: units::pt_to_emu(752.7),
        anchor: Some(Anchor {
            wrap: Wrap::None,
            rel_x: AnchorRel::Page,
            rel_y: AnchorRel::Page,
            x: units::pt_to_emu(191.1),
            y: units::pt_to_emu(53.6),
            layout_in_cell: false,
            ..Default::default()
        }),
        parts: Vec::new(),
        chart_data: None,
        pad: [0.0; 4],
        source_xml: "".into(),
    };
    p.insert_object(0, Inline::Shape(Arc::new(drawing)), &Arc::default());
    table.rows[1].cells[1].blocks = vec![Block::para(p)];
    doc.body = vec![Block::Table(Arc::new(table))];
    let layout = Engine::new().layout(&doc);
    let (x, y) = layout.pages[0].items.iter().find_map(|item| match item {
        Item::Shape { x, y, .. } => Some((*x, *y)),
        _ => None,
    }).unwrap();
    assert!((x - 191.1).abs() < 0.01 && (y - 53.6).abs() < 0.01, "{x}, {y}");
}
