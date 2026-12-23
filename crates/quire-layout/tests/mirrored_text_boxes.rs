//! Text stays upright in a VML shape that's turned or mirrored, a header's text goes around frames
//! only from Word 2013 on (the body always does), spaces after a tab don't stretch in justified
//! lines, and an offset shadow takes room (measured in Word).

use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

fn boxed(rot: f32, (flip_h, flip_v): (bool, bool), upright: Upright, shadow: Option<ShapeShadow>, anchor: Anchor) -> Document {
    let part = ShapePart {
        rect: [0.0, 0.0, 1.0, 1.0],
        rot,
        flip_h,
        flip_v,
        geom: Geom::Preset("rect".into(), Vec::new()),
        fill: Some(0xFF),
        line: None,
        line_w: 0.0,
        image: None,
        text: vec![Block::para(Paragraph::new("Hello", Arc::default()))],
        insets: [40.0, 30.0, 10.0, 5.0],
        v_align: VAlign::Top,
        fit_text: false,
        no_wrap: false,
        text_rot: 0.0,
        warp: None,
        effects: ShapeEffects { upright, shadow, ..Default::default() },
    };
    let d = Drawing { cx: units::pt_to_emu(200.0), cy: units::pt_to_emu(80.0), anchor: Some(anchor), parts: vec![part], chart_data: None, pad: [0.0; 4], source_xml: "<w:pict/>".into() };
    let mut p = Paragraph::default();
    p.insert_object(0, Inline::Shape(Arc::new(d)), &Arc::default());
    let mut doc = Document::default();
    doc.body = vec![Block::para(p)];
    doc
}

/// The corner of the text's box in a 200 by 80pt shape at (100, 100), and the text's turn.
fn text_at(rot: f32, flips: (bool, bool), upright: Upright) -> (i32, i32, i32) {
    let at = units::pt_to_emu(100.0);
    let anchor = Anchor { wrap: Wrap::None, rel_x: AnchorRel::Page, rel_y: AnchorRel::Page, x: at, y: at, ..Default::default() };
    let l = Engine::new().layout(&boxed(rot, flips, upright, None, anchor));
    let text = l.pages[0].items.iter().find_map(|i| if let Item::Shape { text, .. } = i { text.first() } else { None }).expect("text");
    let Item::Para(p) = &text.items[0] else { panic!() };
    (p.x.round() as i32, p.oy.round() as i32, text.rot.rem_euclid(360.0).round() as i32)
}

#[test]
fn vml_text_stays_upright_with_its_insets_turned() {
    let vml = |rot, h, v| text_at(rot, (h, v), Upright::WithInsets);
    assert_eq!(vml(0.0, false, false), (140, 130, 0));
    assert_eq!(vml(0.0, true, false), (110, 130, 0));
    assert_eq!(vml(0.0, false, true), (140, 105, 0));
    assert_eq!(vml(30.0, false, false), (140, 130, 0));
    assert_eq!(vml(180.0, false, false), (110, 105, 0));
    // The box on its side is 80 by 200pt from (160, 40).
    assert_eq!(vml(90.0, false, false), (165, 80, 0));
    assert_eq!(vml(270.0, false, false), (190, 50, 0));
}

#[test]
fn other_text_turns_unless_upright() {
    assert_eq!(text_at(0.0, (true, false), Upright::No), (140, 130, 0));
    assert_eq!(text_at(0.0, (false, true), Upright::No), (140, 130, 180));
    assert_eq!(text_at(180.0, (false, true), Upright::No), (140, 130, 0));
    assert_eq!(text_at(180.0, (false, false), Upright::InsideInsets), (140, 130, 0));
    // Inside its insets the box is 150 by 45pt about (215, 152.5).
    let (x, y, rot) = text_at(90.0, (false, false), Upright::InsideInsets);
    assert!((192..=193).contains(&x) && (77..=78).contains(&y) && rot == 0, "{x} {y}");
}

#[test]
fn an_offset_shadow_counts_in_alignment() {
    let at = |shadow: Option<ShapeShadow>| {
        let anchor = Anchor { wrap: Wrap::None, rel_x: AnchorRel::Page, rel_y: AnchorRel::Page, x: 0, y: 0, align_x: Some(PosAlign::Start), align_y: Some(PosAlign::Start), ..Default::default() };
        let l = Engine::new().layout(&boxed(0.0, (false, false), Upright::WithInsets, shadow, anchor));
        l.pages[0].items.iter().find_map(|i| if let Item::Shape { x, y, .. } = i { Some((*x, *y)) } else { None }).expect("the shape")
    };
    let shadow = ShapeShadow::new(-80.0, 36.0, 0xFF);
    assert_eq!(shadow.room(), [80.0, 0.0, 0.0, 36.0]);
    let (plain, shadowed) = (at(None), at(Some(shadow)));
    assert!((shadowed.0 - plain.0 - 80.0).abs() < 0.8 && (shadowed.1 - plain.1).abs() < 0.1, "{plain:?} {shadowed:?}");
}

#[test]
fn picture_brightness_goes_half_before_contrast() {
    let grey = |bright, contrast, v: u8| {
        let mut px = [v, v, v, 255];
        ImageAdjust { bright, contrast, ..Default::default() }.apply(&mut px, false);
        px[0]
    };
    assert_eq!((grey(0.0, 0.0, 100), grey(0.4, 0.0, 100)), (100, 202));
    // A washed-out watermark: (v + b/2 - 1/2) * gain + 1/2 + b/2.
    assert_eq!((grey(0.7, -0.7, 0), grey(0.7, -0.7, 255)), (205, 255));
}

fn para(text: &str, extra: Option<&str>) -> Block {
    let mut p = Paragraph::new(text, Arc::default());
    p.props.extra = extra.map(Into::into);
    Block::para(p)
}

/// The first x of the header's text and of the body's, beside a 150pt wide frame in the header.
fn beside_frame(mode: u32) -> (f32, f32) {
    let mut doc = Document::default();
    Arc::make_mut(&mut doc.settings).compat_mode = mode as _;
    let frame = r#"<w:framePr w:w="3000" w:h="2000" w:hRule="exact" w:wrap="around" w:vAnchor="text" w:hAnchor="margin" w:y="1"/>"#;
    Arc::make_mut(&mut doc.header_footers).push(HeaderFooter { kind: HfKind::Header, blocks: vec![para("F", Some(frame)), para("Header", None)] });
    let s = Arc::make_mut(&mut doc.final_section);
    s.headers.default = Some(0);
    (s.page_w, s.page_h, s.margin_left, s.margin_right, s.margin_top) = (12_240, 15_840, 1440, 1440, 1440);
    s.header_dist = 720;
    doc.body = vec![para("Body", None)];
    let page = Engine::new().layout(&doc).pages[0].clone();
    let x = |items: &[Item], t: &str| {
        items.iter().find_map(|i| if let Item::Para(p) = i { (p.layout.shaped.text.as_ref() as &str == t).then(|| p.x + p.layout.lines[0].left) } else { None }).expect("text")
    };
    (x(&page.hf_items, "Header"), x(&page.items, "Body"))
}

#[test]
fn header_text_goes_around_frames_from_2013_on() {
    let (header, body) = beside_frame(14);
    assert!((header - 72.0).abs() < 1.0 && (body - 222.0).abs() < 1.0, "{header} {body}");
    let (header, body) = beside_frame(15);
    assert!((header - 222.0).abs() < 1.0 && (body - 222.0).abs() < 1.0, "{header} {body}");
}

#[test]
fn spaces_after_a_tab_do_not_stretch() {
    let words = "word ".repeat(40);
    let mut p = Paragraph::new(&format!("a\t {words}"), Arc::default());
    p.props.align = Some(Align::Justify);
    let mut doc = Document::default();
    doc.body = vec![Block::para(p)];
    let l = Engine::new().layout(&doc);
    let Some(Item::Para(p)) = l.pages[0].items.iter().find(|i| matches!(i, Item::Para(_))) else { panic!() };
    let adv: Vec<f32> = p.layout.shaped.clusters.iter().zip(&p.layout.advs).filter(|(c, _)| c.kind == Kind::Space).map(|(_, a)| *a).collect();
    assert!(adv[1] > adv[0] + 0.01, "{adv:?}");
}
