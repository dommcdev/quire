use quire_layout::{Engine, Item};
use quire_model::*;

#[test]
fn wide_table_clips_at_outer_box_even_with_insets() {
    let mut table = Table::new(1, 1, 8000, Default::default());
    table.props.align = Some(Align::Center);
    table.props.width = TblWidth {
        w: 8000,
        kind: WidthType::Dxa,
    };
    let part = ShapePart {
        rect: [0.0, 0.0, 1.0, 1.0],
        rot: 0.0,
        flip_h: false,
        flip_v: false,
        geom: Geom::Preset("rect".into(), Vec::new()),
        fill: None,
        line: None,
        line_w: 0.0,
        image: None,
        text: vec![
            Block::Table(table.into()),
            Block::para(Paragraph::default()),
        ],
        insets: [10.0, 0.0, 10.0, 0.0],
        v_align: VAlign::Top,
        fit_text: false,
        no_wrap: false,
        text_rot: 0.0,
        warp: None,
        effects: Default::default(),
    };
    let anchor = Anchor {
        rel_x: AnchorRel::Page,
        rel_y: AnchorRel::Page,
        x: units::pt_to_emu(206.0),
        y: units::pt_to_emu(72.0),
        ..Default::default()
    };
    let drawing = Drawing {
        cx: units::pt_to_emu(200.0),
        cy: units::pt_to_emu(80.0),
        anchor: Some(anchor),
        parts: vec![part],
        chart_data: None,
        pad: [0.0; 4],
        source_xml: "".into(),
    };
    let mut p = Paragraph::default();
    p.insert_object(0, Inline::Shape(drawing.into()), &Default::default());
    let mut doc = Document {
        body: vec![Block::para(p)],
        ..Default::default()
    };
    let mut engine = Engine::new();
    // Word PDF clip rectangles (x, width), in points.
    for (mode, left, width) in [
        (11, 205.25, 201.38),
        (14, 205.25, 201.38),
        (15, 205.97, 199.94),
    ] {
        std::sync::Arc::make_mut(&mut doc.settings).compat_mode = mode;
        let layout = engine.layout(&doc);
        let [x, _, w, _] = layout.pages[0]
            .items
            .iter()
            .find_map(|it| match it {
                Item::Shape {
                    text, x, y, w, h, ..
                } => text[0].window([*x, *y, *w, *h]),
                _ => None,
            })
            .unwrap();
        assert!(
            (x - left).abs() < 0.15 && (w - width).abs() < 0.15,
            "mode {mode}: {x}, {w}"
        );
    }
}
