//! VML WordArt in a font Word doesn't have is set in Arial, not in what running text would be, nor
//! in the font table's alternative (measured in Word).

use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

/// The outlines of WordArt in `font`.
fn outlines(font: &str) -> Vec<Vec<[f32; 2]>> {
    let props = Arc::new(CharProps { fonts: Fonts::all(font), size: Some(72), ..Default::default() });
    let path = TextPath { lines: Geom::Paths(vec![(1.0, 1.0, "M 0 0 L 1 0 M 0 1 L 1 1".into(), false, true)]), fit: false, trim: false, align: Align::Center, spacing: 1.0 };
    let part = ShapePart {
        rect: [0.0, 0.0, 1.0, 1.0],
        rot: 0.0,
        flip_h: false,
        flip_v: false,
        geom: Geom::Paths(Vec::new()),
        fill: Some(0xFF),
        line: None,
        line_w: 0.0,
        image: None,
        text: vec![Block::para(Paragraph::new("Rag", props))],
        insets: [0.0; 4],
        v_align: VAlign::Center,
        fit_text: true,
        no_wrap: false,
        text_rot: 0.0,
        warp: None,
        effects: ShapeEffects { text_path: Some(Arc::new(path)), ..Default::default() },
    };
    let d = Drawing { cx: units::pt_to_emu(120.0), cy: units::pt_to_emu(60.0), anchor: None, parts: vec![part], chart_data: None, pad: [0.0; 4], source_xml: "<w:pict/>".into() };
    let mut p = Paragraph::default();
    p.insert_object(0, Inline::Shape(Arc::new(d)), &Arc::default());
    let mut doc = Document::default();
    doc.font_alts = Arc::new(vec![("Altered".into(), "Times New Roman".into())]);
    doc.body = vec![Block::para(p)];
    let l = Engine::new().layout(&doc);
    let Some(Item::Shape { drawing, .. }) = l.pages[0].items.iter().find(|i| matches!(i, Item::Shape { .. })) else { panic!("no shape") };
    geom::part_paths(&drawing.parts[0], 120.0, 60.0).into_iter().flatten().map(|c| c.points).collect()
}

#[test]
fn fonts_word_lacks_are_arial() {
    let arial = outlines("Arial");
    for font in ["DejaVu Serif", "Liberation Serif", "Liberation Mono", "No Such Serif", "Altered", "Palatino", "Helvetica"] {
        assert!(outlines(font) == arial, "{font}");
    }
    assert!(outlines("Times New Roman") != arial);
}
