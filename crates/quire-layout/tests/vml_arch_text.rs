//! VML WordArt on an arch: Word sizes the text so its letters fill the top half of the shape's
//! ellipse, turns each with the path without bending it, and puts its baseline half an em less the
//! font's descent inside the ellipse.

use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

#[test]
fn arch_text_fills_the_ellipse() {
    let props = Arc::new(CharProps { fonts: Fonts::all("Arial"), size: Some(72), ..Default::default() });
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
        text: vec![Block::para(Paragraph::new("HHHHHHHHHHHH", props))],
        insets: [0.0; 4],
        v_align: VAlign::Center,
        fit_text: true,
        no_wrap: false,
        text_rot: 0.0,
        warp: Some("textArchUp".into()),
        effects: ShapeEffects::default(),
    };
    let size = units::pt_to_emu(200.0);
    let d = Drawing { cx: size, cy: size, anchor: None, parts: vec![part], chart_data: None, pad: [0.0; 4], source_xml: "".into() };
    let mut p = Paragraph::default();
    p.insert_object(0, Inline::Shape(Arc::new(d)), &Arc::default());
    let mut doc = Document::default();
    doc.body = vec![Block::para(p)];
    let l = Engine::new().layout(&doc);
    let Some(Item::Shape { x, y, text, .. }) = l.pages[0].items.iter().find(|i| matches!(i, Item::Shape { .. })) else { panic!("no shape") };
    assert_eq!(text.len(), 12);
    // Word: 36.3pt letters (a 314.2pt path for 8.67 em of text), whatever size is set.
    let Item::Label { style, .. } = &text[0].items[0] else { panic!("no letter") };
    assert!((style.size - 36.25).abs() < 0.1, "{}", style.size);
    // The first letter is turned 7.5° up from vertical, its baseline 89.6pt from the centre.
    assert!((text[0].rot + 82.5).abs() < 0.5, "{}", text[0].rot);
    let r = (text[0].cx - x - 100.0).hypot(text[0].cy - y - 100.0);
    assert!((r - 89.6).abs() < 0.3, "{r}");
    // The letters stand out of the shape; in line with text it moves over to make room.
    assert!((*x - 72.0) > 10.0 && (*y - 72.0) > 10.0, "{x} {y}");
}
