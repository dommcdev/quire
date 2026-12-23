//! VML WordArt on an arch: Word sizes the text so its letters fill the top half of the shape's
//! ellipse, turns each with the path without bending it, and puts its baseline half an em less the
//! font's descent inside the ellipse.

use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

#[test]
fn arch_text_fills_the_ellipse() {
    let props = Arc::new(CharProps { fonts: Fonts::all("Arial"), size: Some(72), ..Default::default() });
    let arch: String = (0..=180).map(|i| (180.0 - i as f32).to_radians()).map(|a| format!("{} {} {} ", if a > 3.14 { "M" } else { "L" }, 0.5 + a.cos() / 2.0, 0.5 - a.sin() / 2.0)).collect();
    let path = TextPath { lines: Geom::Paths(vec![(1.0, 1.0, arch.into(), false, true)]), fit: true, trim: false, align: Align::Center, spacing: 1.0 };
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
        text: vec![Block::para(Paragraph::new("HHHHHHHHHHHH", props))],
        insets: [0.0; 4],
        v_align: VAlign::Center,
        fit_text: true,
        no_wrap: false,
        text_rot: 0.0,
        warp: None,
        effects: ShapeEffects { text_path: Some(Arc::new(path)), ..Default::default() },
    };
    let size = units::pt_to_emu(200.0);
    let d = Drawing { cx: size, cy: size, anchor: None, parts: vec![part], chart_data: None, pad: [0.0; 4], source_xml: "".into() };
    let mut p = Paragraph::default();
    p.insert_object(0, Inline::Shape(Arc::new(d)), &Arc::default());
    let mut doc = Document::default();
    doc.body = vec![Block::para(p)];
    let l = Engine::new().layout(&doc);
    let Some(Item::Shape { x, y, drawing, .. }) = l.pages[0].items.iter().find(|i| matches!(i, Item::Shape { .. })) else { panic!("no shape") };
    let letters: Vec<Vec<[f32; 2]>> = geom::part_paths(&drawing.parts[0], 200.0, 200.0).into_iter().map(|g| g.into_iter().flat_map(|c| c.points).collect()).collect();
    assert_eq!(letters.len(), 12);
    // Word: 36.3pt letters (a 314.2pt path for 8.67 em of text), whatever size is set. The first is
    // turned 7.5° up from vertical, its baseline 89.6pt from the centre.
    let turn = (-82.5f32).to_radians();
    let (sin, cos) = turn.sin_cos();
    let along = |f: fn(f32, f32) -> f32, start: f32, x: f32, y: f32| letters[0].iter().map(|p| (p[0] - 100.0) * x + (p[1] - 100.0) * y).fold(start, f);
    let base = -along(f32::max, f32::MIN, -sin, cos);
    let top = -along(f32::min, f32::MAX, -sin, cos);
    assert!((base - 89.6).abs() < 0.3, "{base}");
    let cap = top - base;
    assert!((cap / 36.25 - 0.70).abs() < 0.04, "{cap}");
    // The letters stand out of the shape; in line with text it moves over to make room.
    assert!((*x - 72.0) > 10.0 && (*y - 72.0) > 10.0, "{x} {y}");
}
