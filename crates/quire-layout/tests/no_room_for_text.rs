//! A turned shape with no room between its insets shows no text, and an alternative for a font Word
//! has never applies (measured in Word).
use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

fn shows(rot: f32, inset: f32) -> bool {
    let part = ShapePart {
        rect: [0.0, 0.0, 1.0, 1.0],
        rot,
        flip_h: false,
        flip_v: false,
        geom: Geom::Preset("rect".into(), Vec::new()),
        fill: None,
        line: Some(0xFF),
        line_w: 1.0,
        image: None,
        text: vec![Block::para(Paragraph::new("Hello", Arc::default()))],
        insets: [7.0, inset, 7.0, inset],
        v_align: VAlign::Center,
        fit_text: false,
        no_wrap: false,
        text_rot: 0.0,
        warp: None,
        effects: ShapeEffects::default(),
    };
    let anchor = Anchor { wrap: Wrap::None, ..Default::default() };
    let d = Drawing { cx: units::pt_to_emu(130.0), cy: units::pt_to_emu(20.0), anchor: Some(anchor), parts: vec![part], chart_data: None, pad: [0.0; 4], source_xml: "".into() };
    let mut p = Paragraph::default();
    p.insert_object(0, Inline::Shape(Arc::new(d)), &Arc::default());
    let doc = Document { body: vec![Block::para(p)], ..Default::default() };
    let l = Engine::new().layout(&doc);
    l.pages[0].items.iter().any(|i| matches!(i, Item::Shape { text, .. } if !text.is_empty()))
}

#[test]
fn turned_text_needs_room() {
    assert!(shows(270.0, 2.0));
    assert!(!shows(270.0, 20.0));
}

#[test]
fn harlow_solid_italic_has_its_own_height() {
    let mut d = Document::default();
    d.font_alts = Arc::new(vec![("Harlow Solid Italic".into(), "Trebuchet MS".into())]);
    let mut p = Paragraph::default();
    p.mark = Arc::new(CharProps { fonts: Fonts::all("Harlow Solid Italic"), size: Some(72), ..Default::default() });
    (p.props.space_before, p.props.space_after, p.props.line) = (Some(0), Some(0), Some(LineSpacing::Multiple(1.0)));
    d.body = vec![Block::para(p)];
    let l = Engine::new().layout(&d);
    let h = l.pages[0].items.iter().find_map(|i| if let Item::Para(p) = i { Some(p.layout.height) } else { None }).unwrap();
    assert!((h - 45.46).abs() < 0.1, "{h}");
}
