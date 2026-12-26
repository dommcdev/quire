use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

#[test]
fn largest_square_side_uses_column_gaps_before_indenting() {
    let pt = units::pt_to_emu;
    let mut eng = Engine::new();
    // Word: 468 pt column, 36 pt left indent. Equal 204 pt gaps switch
    // sides in mode 15. Distances count toward the box on their own side.
    for (mode, x, dist_left, expected) in [
        (11, 204.0, 0.0, 336.0),
        (14, 204.0, 0.0, 336.0),
        (15, 204.0, 0.0, 108.0),
        (14, 205.0, 0.0, 108.0),
        (15, 211.0, 16.0, 343.0),
        (15, 212.0, 16.0, 108.0),
    ] {
        let mut doc = Document::default();
        let section = Arc::make_mut(&mut doc.final_section);
        section.page_w = 12240;
        section.margin_left = 1440;
        section.margin_right = 1440;
        Arc::make_mut(&mut doc.settings).compat_mode = mode;
        let mut p = Paragraph::new("Hi there", Arc::default());
        p.props.indent_left = Some(720);
        let shape = Inline::Shape(Arc::new(Drawing {
            cx: pt(60.0),
            cy: pt(40.0),
            anchor: Some(Anchor {
                wrap: Wrap::Square,
                wrap_side: WrapSide::Largest,
                x: pt(x),
                rel_x: AnchorRel::Column,
                rel_y: AnchorRel::Paragraph,
                dist: [0, 0, pt(dist_left), 0],
                ..Default::default()
            }),
            parts: vec![],
            chart_data: None,
            pad: [0.0; 4],
            source_xml: "".into(),
        }));
        p.insert_object(0, shape, &Arc::default());
        doc.body = vec![Block::para(p)];
        let layout = eng.layout(&doc);
        let start = layout.pages[0]
            .items
            .iter()
            .find_map(|item| match item {
                Item::Para(p) => Some(p.x + p.layout.lines[0].left),
                _ => None,
            })
            .unwrap();
        assert!(
            (start - expected).abs() < 0.1,
            "mode {mode}, x {x}: {start}"
        );
    }
}
