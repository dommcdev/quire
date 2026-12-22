use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

#[test]
fn legacy_wrapped_offset_counts_from_page_column_in_either_cell() {
    // Word mode 14: x=92.06pt for a 20pt offset from the 72pt margin,
    // in either of two 150pt cells with 10pt insets.
    let mut engine = Engine::new();
    for cell in 0..2 {
        let mut doc = Document::default();
        Arc::make_mut(&mut doc.settings).compat_mode = 14;
        let mut table = Table::new(1, 2, 6000, Arc::default());
        table.props.borders = None;
        table.props.cell_margins.left = Some(200);
        table.props.cell_margins.right = Some(200);
        let mut p = Paragraph::new("", Arc::default());
        let drawing = Drawing {
            cx: units::pt_to_emu(60.0),
            cy: units::pt_to_emu(50.0),
            anchor: Some(Anchor {
                x: units::pt_to_emu(20.0),
                layout_in_cell: false,
                ..Default::default()
            }),
            parts: Vec::new(),
            chart_data: None,
            pad: [0.0; 4],
            source_xml: "".into(),
        };
        p.insert_object(0, Inline::Shape(Arc::new(drawing)), &Arc::default());
        table.rows[0].cells[cell].blocks = vec![Block::para(p)];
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
        assert!((x - 92.06).abs() < 0.1, "{x}");
    }
}
