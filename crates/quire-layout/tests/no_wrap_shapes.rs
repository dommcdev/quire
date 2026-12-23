//! A shape whose lines don't wrap is as wide as its text and what its stored size leaves beside
//! the text box; an empty paragraph is as wide as its mark. Its text turns about the shape's
//! centre and its text box is mirrored with it. Measured in Word.

use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

fn placed(cx: f32, cy: f32, part: ShapePart) -> Item {
    let mut d = Document::default();
    let st = Arc::make_mut(&mut d.styles);
    st.default_chars.fonts = Fonts::all("Times New Roman");
    st.default_chars.size = Some(24);
    d.styles_changed();
    let anchor = Anchor { wrap: Wrap::None, rel_x: AnchorRel::Column, rel_y: AnchorRel::Paragraph, ..Default::default() };
    let emu = |v: f32| (v * 12_700.0) as i64;
    let shape = Drawing { cx: emu(cx), cy: emu(cy), anchor: Some(anchor), parts: vec![part], chart_data: None, pad: [0.0; 4], source_xml: "".into() };
    let mut p = Paragraph::new("", Arc::default());
    p.insert_object(0, Inline::Shape(Arc::new(shape)), &Arc::default());
    d.body = vec![Block::para(p)];
    let l = Engine::new().layout(&d);
    l.pages[0].items.iter().find(|i| matches!(i, Item::Shape { .. })).expect("the shape").clone()
}

fn part(geom: &str, text: &str, no_wrap: bool) -> ShapePart {
    ShapePart {
        rect: [0.0, 0.0, 1.0, 1.0],
        rot: 0.0,
        flip_h: false,
        flip_v: false,
        geom: Geom::Preset(geom.into(), Vec::new()),
        fill: None,
        line: Some(0xFF),
        line_w: 1.0,
        image: None,
        text: vec![Block::para(Paragraph::new(text, Arc::default()))],
        insets: [0.0; 4],
        v_align: VAlign::Top,
        fit_text: false,
        no_wrap,
        text_rot: 0.0,
        warp: None,
        effects: ShapeEffects::default(),
    }
}

#[test]
fn width() {
    // 113.4 by 70.85pt with a 1pt outline.
    for (geom, text, word) in [("rect", "", 6.45), ("rect", "Hello", 27.7), ("ellipse", "", 39.65), ("ellipse", "Hello", 60.9), ("diamond", "", 63.15), ("diamond", "Hello", 84.4)] {
        let Item::Shape { w, h, .. } = placed(113.4, 70.85, part(geom, text, true)) else { unreachable!() };
        assert!((w - word).abs() < 0.2 && (h - 70.85).abs() < 0.1, "{geom} {text:?}: {w}, Word {word}");
    }
}

#[test]
fn turned_text() {
    // The text box of this one is at 12.5..87.5, 58.3..91.7pt of 150 by 100pt; its centre as it's
    // turned about the shape's.
    let cases = [
        (0.0, false, false, [50.0, 75.0]),
        (0.0, true, false, [100.0, 75.0]),
        (0.0, false, true, [100.0, 75.0]),
        (180.0, false, false, [100.0, 25.0]),
        (180.0, false, true, [50.0, 25.0]),
        (90.0, false, false, [50.0, 25.0]),
        (90.0, true, false, [50.0, 75.0]),
    ];
    for (rot, flip_h, flip_v, want) in cases {
        let Item::Shape { x, y, text, .. } = placed(150.0, 100.0, ShapePart { rot, flip_h, flip_v, ..part("rtTriangle", "Hello", false) }) else { unreachable!() };
        let got = [text[0].cx - x, text[0].cy - y];
        assert!((got[0] - want[0]).abs() < 0.1 && (got[1] - want[1]).abs() < 0.1, "{rot} {flip_h} {flip_v}: {got:?}, Word {want:?}");
    }
}
