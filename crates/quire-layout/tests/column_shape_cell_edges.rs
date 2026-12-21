use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

#[test]
fn wrapped_column_offset_stops_at_cell_edges_in_word_2013() {
    // Word: a 150pt cell at x=72 with 10pt insets, containing a 60pt shape.
    let mut engine = Engine::new();
    for (offset, expected) in [(-20.0, 72.0), (20.0, 102.0), (200.0, 162.0)] {
        let mut doc = Document::default();
        Arc::make_mut(&mut doc.settings).compat_mode = 15;
        let mut table = Table::new(1, 1, 3000, Arc::default());
        table.props.borders = None;
        table.props.cell_margins.left = Some(200);
        table.props.cell_margins.right = Some(200);
        let mut p = Paragraph::new("", Arc::default());
        let drawing = Drawing {
            cx: units::pt_to_emu(60.0),
            cy: units::pt_to_emu(50.0),
            anchor: Some(Anchor {
                wrap: Wrap::Square,
                rel_x: AnchorRel::Column,
                rel_y: AnchorRel::Paragraph,
                x: units::pt_to_emu(offset),
                layout_in_cell: false,
                ..Default::default()
            }),
            parts: Vec::new(),
            chart_data: None,
            pad: [0.0; 4],
            source_xml: "".into(),
        };
        p.insert_object(0, Inline::Shape(Arc::new(drawing)), &Arc::default());
        table.rows[0].cells[0].blocks = vec![Block::para(p)];
        doc.body = vec![Block::Table(Arc::new(table))];
        let layout = engine.layout(&doc);
        let x = layout.pages[0]
            .items
            .iter()
            .find_map(|item| match item {
                Item::Shape { x, .. } => Some(*x),
                _ => None,
            })
            .unwrap();
        assert!((x - expected).abs() < 0.05, "{x} vs {expected}");
    }
}
