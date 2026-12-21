use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

#[test]
fn auto_fit_shrinks_to_line_plus_after_spacing_and_insets() {
    let mut line = Paragraph::new("Probe", Arc::default());
    line.props.line = Some(LineSpacing::Exact(320));
    line.props.space_before = Some(0);
    line.props.space_after = Some(200);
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
        text: vec![Block::para(line)],
        insets: [4.0, 3.0, 4.0, 3.0],
        v_align: VAlign::Top,
        fit_text: false,
        no_wrap: false,
        text_rot: 0.0,
        warp: None,
        effects: ShapeEffects::default(),
    };
    for xml in [
        r#"<v:textbox style="mso-fit-shape-to-text:t">"#,
        "<wps:bodyPr><a:spAutoFit/></wps:bodyPr>",
    ] {
        let drawing = Drawing {
            cx: 144 * 12700,
            cy: 90 * 12700,
            anchor: Some(Anchor::default()),
            parts: vec![part.clone()],
            chart_data: None,
            pad: [0.0; 4],
            source_xml: xml.into(),
        };
        let mut p = Paragraph::new("", Arc::default());
        p.insert_object(0, Inline::Shape(Arc::new(drawing)), &Arc::default());
        let mut doc = Document::default();
        doc.body = vec![Block::para(p)];
        let layout = Engine::new().layout(&doc);
        let h = layout.pages[0]
            .items
            .iter()
            .find_map(|item| match item {
                Item::Shape { h, .. } => Some(*h),
                _ => None,
            })
            .unwrap();
        // Word: 16 pt exact + 10 pt after + two 3 pt insets.
        assert!((h - 32.0).abs() < 0.1, "{xml}: {h}");
    }
}
