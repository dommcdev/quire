//! VML WordArt between two lines: trimmed text's ink fills the box, other text its advance width
//! by an em; along one line text keeps its size, centred on it (measured in Word).

use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

/// The bounds (left, top, right, bottom) of what's drawn of `text` in a 120×60pt box.
fn ink(text: &str, lines: &str, trim: bool, fit: bool) -> [f32; 4] {
    let props = Arc::new(CharProps { fonts: Fonts::all("Arial"), size: Some(72), ..Default::default() });
    let path = TextPath { lines: Geom::Paths(vec![(1.0, 1.0, lines.into(), false, true)]), fit, trim, align: Align::Center, spacing: 1.0 };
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
        text: vec![Block::para(Paragraph::new(text, props))],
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
    doc.body = vec![Block::para(p)];
    let l = Engine::new().layout(&doc);
    let Some(Item::Shape { drawing, .. }) = l.pages[0].items.iter().find(|i| matches!(i, Item::Shape { .. })) else { panic!("no shape") };
    let points = geom::part_paths(&drawing.parts[0], 120.0, 60.0).into_iter().flatten().flat_map(|c| c.points);
    points.fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |b, p| [b[0].min(p[0]), b[1].min(p[1]), b[2].max(p[0]), b[3].max(p[1])])
}

const BOX: &str = "M 0 0 L 1 0 M 0 1 L 1 1";

#[test]
fn trimmed_ink_fills_the_box() {
    for text in ["HOH", "gy", "HOH\nHOHOH"] {
        let b = ink(text, BOX, true, false);
        assert!(b[0].abs() < 0.1 && b[1].abs() < 0.1 && (b[2] - 120.0).abs() < 0.1 && (b[3] - 60.0).abs() < 0.1, "{text}: {b:?}");
    }
}

#[test]
fn untrimmed_text_is_an_em_high() {
    // Word: a lone H from 4.3 to 47.3 of 60pt, its baseline a descent (0.212 em) up.
    let b = ink("H", BOX, false, false);
    assert!((b[1] - 4.3).abs() < 2.0 && (b[3] - 47.3).abs() < 1.0, "{b:?}");
}

#[test]
fn along_one_line_text_keeps_its_size() {
    let line = "M 0 0.5 L 1 0.5";
    // 36pt capitals, centred on the line: Arial 25.8pt, Liberation Sans 24.77pt.
    let b = ink("HH", line, false, false);
    assert!(
        (24.7..26.8).contains(&(b[3] - b[1])) && ((b[0] + b[2]) / 2.0 - 60.0).abs() < 0.2,
        "{b:?}"
    );
    // Fitted, it's as wide as the line.
    let b = ink("HH", line, false, true);
    assert!(b[2] - b[0] > 100.0 && b[2] < 120.0, "{b:?}");
}
