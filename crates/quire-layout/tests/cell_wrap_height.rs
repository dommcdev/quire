use quire_layout::Engine;
use quire_model::*;
use std::sync::Arc;

#[test]
fn square_wrapped_shape_grows_the_cell_to_its_wrap_bottom() {
    // Word: the paragraph below a borderless table starts at 117, 122 or 127pt
    // with the table at 72pt and a 42pt drawing anchored 3pt below its top.
    let mut engine = Engine::new();
    for (effect, distance, expected) in [(0.0, 0.0, 45.0), (5.0, 0.0, 50.0), (0.0, 10.0, 55.0)] {
        let mut doc = Document::default();
        let mut table = Table::new(1, 1, 6000, Arc::default());
        table.props.borders = None;
        let mut p = Paragraph::new("", Arc::default());
        let drawing = Drawing {
            cx: units::pt_to_emu(42.0),
            cy: units::pt_to_emu(42.0),
            anchor: Some(Anchor {
                wrap: Wrap::Square,
                rel_x: AnchorRel::Column,
                rel_y: AnchorRel::Paragraph,
                x: units::pt_to_emu(100.0),
                y: units::pt_to_emu(3.0),
                dist: [0, units::pt_to_emu(distance), 0, 0],
                layout_in_cell: true,
                ..Default::default()
            }),
            parts: Vec::new(),
            chart_data: None,
            pad: [0.0, 0.0, 0.0, effect],
            source_xml: "".into(),
        };
        p.insert_object(0, Inline::Shape(Arc::new(drawing)), &Arc::default());
        table.rows[0].cells[0].blocks = vec![Block::para(p)];
        doc.body = vec![Block::Table(Arc::new(table))];
        let layout = engine.layout(&doc);
        let row = &layout.tables[0];
        let height = row.bottom - row.top;
        assert!((height - expected).abs() < 0.01, "{height} vs {expected}");
    }
}
