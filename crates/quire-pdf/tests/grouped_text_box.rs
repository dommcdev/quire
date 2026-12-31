//! A text box in a group: Word's PDF has an empty picture behind its text (`mce-wpg`, word-images.md 3.7).

use quire_layout::Engine;
use quire_model::*;

fn pdf(grouped: bool) -> String {
    // 187.45 by 33.28 pt with an outline of 0.75 pt.
    let part = ShapePart {
        rect: [0.0, 0.0, 1.0, 1.0],
        rot: 0.0,
        flip_h: false,
        flip_v: false,
        geom: Geom::Preset("rect".into(), Vec::new()),
        fill: None,
        line: Some(0xFF),
        line_w: 0.75,
        image: None,
        text: vec![Block::para(Paragraph::new("first", Default::default()))],
        insets: [7.2, 3.6, 7.2, 3.6],
        v_align: VAlign::Top,
        fit_text: false,
        no_wrap: false,
        text_rot: 0.0,
        warp: None,
        effects: ShapeEffects { text_box: Some(TextBox { hidden_line: 0.0, grouped }), ..Default::default() },
    };
    let drawing = Drawing { cx: 2_380_655, cy: 422_607, anchor: None, parts: vec![part], chart_data: None, pad: [0.0; 4], source_xml: "".into() };
    let mut p = Paragraph::default();
    p.insert_object(0, Inline::Shape(drawing.into()), &Default::default());
    let doc = Document { body: vec![Block::para(p)], ..Default::default() };
    let mut engine = Engine::new();
    let layout = engine.layout(&doc);
    String::from_utf8_lossy(&quire_pdf::export(&doc, &layout, &mut engine).unwrap()).into_owned()
}

#[test]
fn has_an_empty_picture_behind_its_text() {
    let grouped = pdf(true);
    assert!(grouped.contains("/Width 518") && grouped.contains("/Height 70"));
    assert!(!pdf(false).contains("/Subtype /Image") && !pdf(false).contains("/Subtype/Image"));
}
