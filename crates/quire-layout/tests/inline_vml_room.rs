//! An in-line VML drawing's line makes room for what's drawn outside its box, outlines included, in
//! whole pixels: a group's on the sides it's on, a lone shape's all on its right and bottom.
//! Measured in Word.
use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

fn part(rect: [f32; 4], line: Option<f32>) -> ShapePart {
    ShapePart {
        rect,
        rot: 0.0,
        flip_h: false,
        flip_v: false,
        geom: Geom::Preset("rect".into(), Vec::new()),
        fill: Some(0xFF),
        line: line.map(|_| 0),
        line_w: line.unwrap_or(0.0),
        image: None,
        text: Vec::new(),
        insets: [0.0; 4],
        v_align: VAlign::Top,
        fit_text: false,
        no_wrap: false,
        text_rot: 0.0,
        warp: None,
        effects: ShapeEffects::default(),
    }
}

/// How far a 100×50 drawing is from the text's left edge, and the widths of it with its room and the
/// height of its line over those of one whose parts stay inside.
fn room(xml: &str, parts: Vec<ShapePart>) -> (f32, f32, f32) {
    let measure = |parts| {
        let d = Drawing { cx: units::pt_to_emu(100.0), cy: units::pt_to_emu(50.0), anchor: None, parts, chart_data: None, pad: [0.0; 4], source_xml: xml.into() };
        let mut p = Paragraph::default();
        p.props.line = Some(LineSpacing::Multiple(1.0));
        p.insert_object(0, Inline::Shape(Arc::new(d)), &Arc::default());
        let mut doc = Document::default();
        doc.body = vec![Block::para(p)];
        let page = Engine::new().layout(&doc).pages[0].clone();
        let x = page.items.iter().find_map(|i| if let Item::Shape { x, .. } = i { Some(*x) } else { None }).expect("the shape");
        let (left, right, h) = page.items.iter().find_map(|i| if let Item::Para(p) = i { Some((p.layout.lines[0].left, p.layout.lines[0].right, p.layout.lines[0].height)) } else { None }).expect("its line");
        (x, right - left, h)
    };
    let (inside, it) = (measure(vec![part([0.0, 0.0, 1.0, 1.0], None)]), measure(parts));
    (it.0 - inside.0, it.1 - inside.1, it.2 - inside.2)
}

fn close(got: (f32, f32, f32), want: (f32, f32, f32)) {
    assert!((got.0 - want.0).abs() < 0.1 && (got.1 - want.1).abs() < 0.1 && (got.2 - want.2).abs() < 0.1, "{got:?}, not {want:?}");
}

#[test]
fn a_line_makes_room_for_what_stands_out_of_a_vml_drawing() {
    let group = |rect, line| room("<w:pict><v:group/></w:pict>", vec![part([0.0, 0.0, 1.0, 1.0], None), part(rect, line)]);
    // 20 points out on the left, without an outline and with one of 6 points; on the right; above.
    close(group([-0.2, 0.2, 0.1, 0.2], None), (20.25, 20.25, 0.0));
    close(group([-0.2, 0.2, 0.1, 0.2], Some(6.0)), (23.25, 23.25, 0.0));
    close(group([1.1, 0.2, 0.1, 0.2], None), (0.0, 20.0, 0.0));
    close(group([0.1, -0.4, 0.1, 0.2], None), (0.0, 0.0, 20.25));
    let whole = |xml| room(xml, vec![part([0.0, 0.0, 1.0, 1.0], Some(6.0))]);
    close(whole("<w:pict><v:group/></w:pict>"), (3.0, 6.5, 6.25));
    close(whole("<w:pict><v:rect/></w:pict>"), (0.0, 6.5, 6.25));
}
