use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

#[test]
fn unwrapped_column_offset_uses_the_wrapped_line_in_legacy_word() {
    let pt = units::pt_to_emu;
    let shape = |wrap, x, width| {
        Inline::Shape(Arc::new(Drawing {
            cx: pt(width),
            cy: pt(50.0),
            anchor: Some(Anchor {
                wrap,
                x: pt(x),
                rel_x: AnchorRel::Column,
                rel_y: AnchorRel::Paragraph,
                dist: [0, 0, pt(9.0), pt(9.0)],
                ..Default::default()
            }),
            parts: vec![],
            chart_data: None,
            pad: [0.0; 4],
            source_xml: "".into(),
        }))
    };
    let mut eng = Engine::new();
    for reverse in [false, true] {
        let mut p = Paragraph::new("Test", Arc::default());
        p.insert_object(0, shape(Wrap::None, -64.5, 71.35), &Arc::default());
        p.insert_object(
            if reverse { 0 } else { OBJ.len_utf8() },
            shape(Wrap::Square, 3.55, 39.6),
            &Arc::default(),
        );
        for (mode, expected) in [(11, 44.35), (14, 44.35), (15, -7.8)] {
            let mut doc = Document::default();
            Arc::make_mut(&mut doc.final_section).margin_left = 1134;
            Arc::make_mut(&mut doc.settings).compat_mode = mode;
            doc.body = vec![Block::para(p.clone())];
            let layout = eng.layout(&doc);
            let x = layout.pages[0]
                .items
                .iter()
                .find_map(|item| match item {
                    Item::Shape { x, w, .. } if *w > 70.0 => Some(*x),
                    _ => None,
                })
                .unwrap();
            assert!((x - expected).abs() < 0.01, "{mode} {reverse}: {x}");
        }
    }
}
