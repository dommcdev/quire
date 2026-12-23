//! Where floating objects anchored in a text frame go, and frames at the bottom of the page or
//! around a picture wider than the column. Measured in Word.
use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

fn exact(text: &str) -> Paragraph {
    let mut p = Paragraph::new(text, Arc::default());
    p.props.line = Some(LineSpacing::Exact(240));
    p
}

fn drawing(anchor: Option<Anchor>, w: f32) -> Inline {
    Inline::Shape(Arc::new(Drawing { cx: units::pt_to_emu(w), cy: units::pt_to_emu(10.0), anchor, parts: Vec::new(), chart_data: None, pad: [0.0; 4], source_xml: "".into() }))
}

/// The shape's place in a frame at 200 points from the left and 100 down from the second line.
fn place(mode: u8, rel_x: AnchorRel, rel_y: AnchorRel) -> (f32, f32) {
    let mut p = exact("frame");
    p.props.extra = Some(r#"<w:framePr w:w="3000" w:wrap="around" w:vAnchor="text" w:hAnchor="page" w:x="4000" w:y="2000"/>"#.into());
    let a = Anchor { rel_x, rel_y, x: units::pt_to_emu(10.0), y: units::pt_to_emu(30.0), ..Default::default() };
    p.insert_object(0, drawing(Some(a), 20.0), &Arc::default());
    let mut d = Document { body: [exact("a"), p, exact("b")].map(Block::para).into(), ..Default::default() };
    Arc::make_mut(&mut d.settings).compat_mode = mode;
    let s = Arc::make_mut(&mut d.final_section);
    (s.margin_top, s.margin_left) = (1440, 1440);
    Engine::new().layout(&d).pages[0].items.iter().find_map(|i| if let Item::Shape { x, y, .. } = i { Some((*x, *y)) } else { None }).unwrap()
}

#[test]
fn objects_in_a_frame_go_by_it_or_the_page() {
    let near = |a: (f32, f32), b: (f32, f32)| assert!((a.0 - b.0).abs() < 0.1 && (a.1 - b.1).abs() < 0.1, "{a:?} {b:?}");
    use AnchorRel::*;
    // The frame is at 72 + 12 + 100.
    near(place(15, Column, Paragraph), (210.0, 214.0));
    near(place(15, Page, Page), (210.0, 214.0));
    near(place(15, Margin, Margin), (210.0, 286.0));
    near(place(14, Column, Paragraph), (210.0, 130.0));
    near(place(14, Page, Page), (10.0, 30.0));
    near(place(14, Margin, Margin), (82.0, 102.0));
}

#[test]
fn a_frame_stays_on_the_page() {
    let mut p = exact("frame");
    p.props.extra = Some(r#"<w:framePr w:w="3000" w:h="3000" w:hRule="exact" w:wrap="around" w:vAnchor="page" w:hAnchor="page" w:x="4000" w:y="14000"/>"#.into());
    let mut d = Document { body: [p, exact("b")].map(Block::para).into(), ..Default::default() };
    Arc::make_mut(&mut d.final_section).page_h = 15840;
    let y = Engine::new().layout(&d).pages[0].items.iter().find_map(|i| match i {
        Item::Para(p) if &*p.layout.shaped.text == "frame" => Some(p.oy),
        _ => None,
    });
    assert!((y.unwrap() - 642.0).abs() < 0.1, "{y:?}");
}

#[test]
fn a_frame_is_as_wide_as_its_picture() {
    let mut p = Paragraph::new("", Arc::default());
    p.props.extra = Some(r#"<w:framePr w:wrap="around" w:vAnchor="text" w:hAnchor="page" w:x="200" w:y="200"/>"#.into());
    p.props.shading = Some(Some(Rgb(0xFF0000)));
    p.insert_object(0, drawing(None, 500.0), &Arc::default());
    let mut d = Document { body: [p, exact("b")].map(Block::para).into(), ..Default::default() };
    let s = Arc::make_mut(&mut d.final_section);
    (s.page_w, s.margin_left, s.margin_right) = (12240, 1440, 1440);
    let w = Engine::new().layout(&d).pages[0].items.iter().filter_map(|i| if let Item::Rect { w, .. } = i { Some(*w) } else { None }).fold(0.0, f32::max);
    assert!((w - 500.0).abs() < 1.0, "{w}");
}
