//! A wrapped object in a header or footer, placed by the margins that header or footer pushes:
//! from Word 2013 on its text goes around it, also the text above its anchor, and a footer moves
//! up to make room. Before that only the page's text does. Measured in Word (modes 14 and 15).

use std::sync::Arc;

use quire_layout::{Engine, Item};
use quire_model::*;

/// A line of 12 points.
fn line(text: &str) -> Paragraph {
    let mut p = Paragraph::new(text, Arc::default());
    p.props = ParaProps { space_before: Some(0), space_after: Some(0), line: Some(LineSpacing::Exact(240)), ..p.props };
    p
}

/// Five lines, the second with an object 20 points high across the page and `y` points from the
/// margin's area: the object's top, the lines' tops and where the page's text starts and ends.
fn placed(mode: u8, kind: HfKind, y: f32) -> (i32, Vec<i32>, (i32, i32)) {
    let rel_y = if kind == HfKind::Footer { AnchorRel::EndMargin } else { AnchorRel::StartMargin };
    let anchor = Anchor { wrap: Wrap::TopBottom, rel_x: AnchorRel::Page, rel_y, y: units::pt_to_emu(y), dist: [0; 4], ..Default::default() };
    let part = ShapePart {
        rect: [0.0, 0.0, 1.0, 1.0],
        rot: 0.0,
        flip_h: false,
        flip_v: false,
        geom: Geom::Preset("rect".into(), Vec::new()),
        fill: Some(0xFF),
        line: None,
        line_w: 0.0,
        image: None,
        text: Vec::new(),
        insets: [0.0; 4],
        v_align: VAlign::Top,
        fit_text: false,
        no_wrap: false,
        text_rot: 0.0,
        warp: None,
        effects: ShapeEffects::default(),
    };
    let d = Drawing { cx: units::pt_to_emu(612.0), cy: units::pt_to_emu(20.0), anchor: Some(anchor), parts: vec![part], chart_data: None, pad: [0.0; 4], source_xml: "<w:pict/>".into() };
    let mut blocks: Vec<Paragraph> = (0..5).map(|_| line("text")).collect();
    blocks[1].insert_object(0, Inline::Shape(Arc::new(d)), &Arc::default());
    let mut doc = Document { body: (0..70).map(|_| Block::para(line("body"))).collect(), ..Default::default() };
    let hf = HeaderFooter { kind, blocks: blocks.into_iter().map(Block::para).collect() };
    Arc::make_mut(&mut doc.header_footers).push(hf);
    let s = Arc::make_mut(&mut doc.final_section);
    (s.page_w, s.page_h) = (12_240, 15_840);
    (s.margin_left, s.margin_right, s.margin_top, s.margin_bottom, s.header_dist, s.footer_dist) = (1440, 1440, 1440, 1440, 720, 720);
    if kind == HfKind::Footer { s.footers.default = Some(0) } else { s.headers.default = Some(0) }
    Arc::make_mut(&mut doc.settings).compat_mode = mode.into();
    let page = Engine::new().layout(&doc).pages[0].clone();
    let items = || page.hf_items.iter().chain(&page.items);
    let object = items().find_map(|i| if let Item::Shape { y, .. } = i { Some(y.round() as i32) } else { None }).unwrap();
    let tops = |footer: bool| {
        items().filter_map(move |i| match i {
            Item::Para(p) if matches!(p.story, Story::HeaderFooter(_)) == footer => Some(p.bottom().round() as i32 - 12),
            _ => None,
        })
    };
    (object, tops(true).collect(), (tops(false).min().unwrap(), tops(false).max().unwrap() + 12))
}

#[test]
fn a_footer_makes_room_for_what_is_wrapped_in_it() {
    use HfKind::Footer;
    let plain = [696, 708, 720, 732, 744];
    assert_eq!(placed(15, Footer, 0.0), (676, plain.into(), (72, 672)));
    assert_eq!(placed(15, Footer, 20.0), (688, vec![668, 708, 720, 732, 744], (72, 660)));
    assert_eq!(placed(15, Footer, 40.0), (712, vec![672, 684, 696, 732, 744], (72, 672)));
    // Before Word 2013 the footer's text stays, and the page's goes around the object.
    assert_eq!(placed(14, Footer, 20.0), (716, plain.into(), (72, 696)));
    assert_eq!(placed(14, Footer, -30.0), (666, plain.into(), (72, 660)));
}

#[test]
fn header_text_above_the_anchor_moves_too() {
    use HfKind::Header;
    assert_eq!(placed(15, Header, 30.0).0, 30);
    assert_eq!(placed(15, Header, 30.0).1, [50, 62, 74, 86, 98]);
    assert_eq!(placed(14, Header, 30.0).1, [36, 48, 60, 72, 84]);
}
