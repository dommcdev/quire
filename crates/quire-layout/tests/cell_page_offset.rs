use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

#[test]
fn unwrapped_cell_offset_can_cross_column_and_starts_at_cell_top() {
    let mut engine = Engine::new();
    for rel_y in [AnchorRel::Page, AnchorRel::Margin] {
        let mut doc = Document::default();
        let mut table = Table::new(1, 2, 4000, Arc::default());
        table.props.borders = None;
        table.props.cell_margins.left = Some(10);
        let mut p = Paragraph::new("Third", Arc::default());
        let drawing = Drawing {
            cx: units::pt_to_emu(60.0),
            cy: units::pt_to_emu(30.0),
            anchor: Some(Anchor {
                wrap: Wrap::None,
                behind: true,
                rel_x: AnchorRel::Column,
                rel_y,
                x: units::pt_to_emu(120.0),
                y: units::pt_to_emu(30.0),
                layout_in_cell: true,
                ..Default::default()
            }),
            parts: Vec::new(),
            chart_data: None,
            pad: [0.0; 4],
            source_xml: "".into(),
        };
        p.insert_object(0, Inline::Shape(Arc::new(drawing)), &Arc::default());
        table.rows[0].cells[0].blocks = vec![
            Block::para(Paragraph::new("First", Arc::default())),
            Block::para(Paragraph::new("Second", Arc::default())),
            Block::para(p),
        ];
        doc.body = vec![Block::Table(Arc::new(table))];
        let layout = engine.layout(&doc);
        let (x, y) = layout.pages[0]
            .items
            .iter()
            .find_map(|i| match i {
                Item::Shape { x, y, .. } => Some((*x, *y)),
                _ => None,
            })
            .unwrap();
        // Word: x=192.5, y=102 with the first paragraph at x=72.5 and cell top at 72.
        assert!(
            (x - 192.5).abs() < 0.01 && (y - 102.0).abs() < 0.01,
            "{x}, {y}"
        );
    }
}
