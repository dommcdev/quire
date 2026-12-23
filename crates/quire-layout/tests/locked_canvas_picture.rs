//! A locked canvas is a picture of what's painted at its own size, stretched over the drawing's
//! box (measured in Word).

use quire_layout::{Engine, Item};
use quire_model::*;

/// A 300×200pt canvas in a drawing `w` by `h` points.
fn canvas(w: f32, h: f32, parts: Vec<ShapePart>) -> (std::sync::Arc<Drawing>, Vec<quire_layout::ShapeText>) {
    let mut doc = Document::default();
    let mut d = Drawing { cx: units::pt_to_emu(w), cy: units::pt_to_emu(h), anchor: None, parts, chart_data: None, pad: [0.0; 4], source_xml: "".into() };
    d.parts[0].effects.canvas = Some([300.0, 200.0]);
    let mut p = Paragraph::default();
    p.insert_object(0, Inline::Shape(d.into()), &Default::default());
    doc.body = vec![Block::para(p)];
    let laid = Engine::new().layout(&doc);
    laid.pages[0]
        .items
        .iter()
        .find_map(|it| match it {
            Item::Shape { drawing, text, .. } => Some((drawing.clone(), text.clone())),
            _ => None,
        })
        .unwrap()
}

/// A shape at `[x, y, w, h]` points in the canvas, outlined 4pt wide.
fn shape([x, y, w, h]: [f32; 4], text: &str) -> ShapePart {
    let props = CharProps { size: Some(40), ..Default::default() };
    ShapePart {
        rect: [x / 300.0, y / 200.0, w / 300.0, h / 200.0],
        rot: 0.0,
        flip_h: false,
        flip_v: false,
        geom: Geom::Preset("rect".into(), Vec::new()),
        fill: Some(0xFFFF_66FF),
        line: Some(0x0000_FFFF),
        line_w: 4.0,
        image: None,
        text: if text.is_empty() {
            Vec::new()
        } else {
            let mut p = Paragraph::default();
            p.insert_str(0, text, &props.into());
            vec![Block::para(p)]
        },
        insets: [7.2, 3.6, 7.2, 3.6],
        v_align: VAlign::Top,
        fit_text: false,
        no_wrap: true,
        text_rot: 0.0,
        warp: None,
        effects: ShapeEffects::default(),
    }
}

fn close(a: f32, b: f32) {
    assert!((a - b).abs() < 0.01, "{a} instead of {b}");
}

#[test]
fn outlines_and_all_fill_the_box() {
    // From -2 to 302pt across and -2 to 202pt down, at half the size.
    let (d, _) = canvas(150.0, 100.0, vec![shape([0.0, 0.0, 120.0, 60.0], ""), shape([180.0, 140.0, 120.0, 60.0], "")]);
    close(d.parts[0].rect[0], 2.0 / 304.0);
    close(d.parts[1].rect[0] + d.parts[1].rect[2], 302.0 / 304.0);
    close(d.parts[1].rect[1] + d.parts[1].rect[3], 202.0 / 204.0);
    close(d.parts[0].line_w, 4.0 * (150.0f32 / 304.0 * 100.0 / 204.0).sqrt());
}

#[test]
fn a_shape_smaller_than_the_canvas_grows() {
    let (d, _) = canvas(300.0, 200.0, vec![shape([50.0, 50.0, 100.0, 60.0], "")]);
    close(d.parts[0].rect[2], 100.0 / 104.0);
    close(d.parts[0].rect[3], 60.0 / 64.0);
}

#[test]
fn text_is_stretched_too() {
    let two = || vec![shape([-20.0, -20.0, 340.0, 240.0], "Text"), shape([180.0, 140.0, 20.0, 20.0], "")];
    let (_, text) = canvas(150.0, 200.0, two());
    close(text[0].scale[0], 150.0 / 344.0);
    close(text[0].scale[1], 200.0 / 244.0);
}
