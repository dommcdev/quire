//! DrawingML WordArt (`a:prstTxWarp`): the ink of the text, wrapped in the shape as usual, fills the
//! room between the preset's lines from inset to inset (measured in Word).

use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

/// The drawing of `text` bent to `warp` in a 120×60pt box inset by 10pt at its left, laid out.
fn drawn(text: &[&str], warp: &str, adj: Option<i64>, props: CharProps) -> Arc<Drawing> {
    let props = Arc::new(CharProps { fonts: Fonts::all("Carlito"), size: Some(36), ..props });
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
        text: text.iter().map(|t| Block::para(Paragraph::new(t, props.clone()))).collect(),
        insets: [10.0, 0.0, 0.0, 0.0],
        v_align: VAlign::Top,
        fit_text: false,
        no_wrap: false,
        text_rot: 0.0,
        warp: Some(warp.into()),
        effects: ShapeEffects { warp_adj: adj.map(|v| ("adj".into(), v)).into_iter().collect(), ..Default::default() },
    };
    let d = Drawing { cx: units::pt_to_emu(120.0), cy: units::pt_to_emu(60.0), anchor: None, parts: vec![part], chart_data: None, pad: [0.0; 4], source_xml: "<w:drawing/>".into() };
    let mut p = Paragraph::default();
    p.insert_object(0, Inline::Shape(Arc::new(d)), &Arc::default());
    let mut doc = Document::default();
    doc.body = vec![Block::para(p)];
    let l = Engine::new().layout(&doc);
    let Some(Item::Shape { drawing, .. }) = l.pages[0].items.iter().find(|i| matches!(i, Item::Shape { .. })) else { panic!("no shape") };
    drawing.clone()
}

/// The points of a drawing's text, which is the part after its shape.
fn points(d: &Drawing) -> Vec<[f32; 2]> {
    geom::part_paths(&d.parts[1], 120.0, 60.0).into_iter().flatten().flat_map(|c| c.points).collect()
}

fn bounds(points: &[[f32; 2]]) -> [f32; 4] {
    points.iter().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |b, p| [b[0].min(p[0]), b[1].min(p[1]), b[2].max(p[0]), b[3].max(p[1])])
}

fn close(a: [f32; 4], b: [f32; 4]) {
    assert!(a.iter().zip(b).all(|(a, b)| (a - b).abs() < 0.2), "{a:?} != {b:?}");
}

#[test]
fn ink_fills_the_plain_box() {
    // Spaces around it don't count, and lines share the height.
    for text in [&["HH"][..], &["xgx"], &["  HH  "], &["HHH", "HHH"]] {
        close(bounds(&points(&drawn(text, "textPlain", None, CharProps::default()))), [10.0, 0.0, 120.0, 60.0]);
    }
}

#[test]
fn lines_bend_letters() {
    // The top goes from halfway down (or as `adj` says) up to the middle.
    for (adj, edge) in [(None, 30.0), (Some(20_000), 12.0)] {
        let p = points(&drawn(&["HHHHH"], "textTriangle", adj, CharProps::default()));
        close(bounds(&p), [10.0, bounds(&p)[1], 120.0, 60.0]);
        assert!(bounds(&p)[1] < 4.0);
        let left: Vec<_> = p.iter().copied().filter(|p| p[0] < 10.1).collect();
        close(bounds(&left), [10.0, edge, 10.0, 60.0]);
    }
    // One line of text keeps to the first pair of lines.
    let b = bounds(&points(&drawn(&["HHHH"], "textArchUpPour", None, CharProps::default())));
    assert!(b[1] < 1.0 && b[3] < 30.2, "{b:?}");
}

#[test]
fn letters_keep_their_paint() {
    let red = CharProps { color: Some(Color::Rgb(Rgb(0xCC0000))), ..Default::default() };
    let part = |c: CharProps| drawn(&["HH"], "textWave1", None, c).parts[1].clone();
    let p = part(red.clone());
    assert_eq!((p.fill, p.line), (Some(0xCC0000FF), None));
    // Hollow with an outline of its own: nothing inside, so the outline casts the shadow.
    let p = part(CharProps { outline: Some(true), text_stroke: Some(TextStroke { width: 12_700, color: Some(Rgb(0xFF)), alpha: 1.0, gradient: None, pen: Default::default() }), ..red });
    assert_eq!((p.fill, p.line, p.line_w), (None, Some(0x0000FFFF), 1.0));
}

#[test]
fn unknown_warps_leave_text_alone() {
    assert_eq!(drawn(&["HH"], "textNonsense", None, CharProps::default()).parts.len(), 1);
}
