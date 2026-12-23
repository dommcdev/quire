//! Where an object goes that may not overlap one already placed (`allowOverlap="0"`, measured in
//! Word).

use std::sync::Arc;

use quire_layout::{Engine, Item};
use quire_model::*;

struct Obj {
    at: [f32; 2],
    size: [f32; 2],
    overlap: bool,
    wrap: Wrap,
    pad: [f32; 4],
}

const A: Obj = Obj { at: [200.0, 200.0], size: [100.0, 80.0], overlap: true, wrap: Wrap::Square, pad: [0.0; 4] };

fn b(at: [f32; 2], size: [f32; 2]) -> Obj {
    Obj { at, size, overlap: false, wrap: Wrap::Square, pad: [0.0; 4] }
}

/// Where the second of two objects goes, on a Letter page or one `page` twips big with a column
/// from 144 to 275.6pt, and offsets down from the page or else the paragraph.
fn second(compat: u8, page: Option<i32>, objects: [Obj; 2]) -> (i32, i32) {
    let mut p = Paragraph::default();
    p.props.space_before = Some(0);
    for (i, o) in objects.into_iter().enumerate() {
        let rel_y = if page.is_some() { AnchorRel::Paragraph } else { AnchorRel::Page };
        let anchor = Anchor { wrap: o.wrap, allow_overlap: o.overlap, dist: [0; 4], rel_x: AnchorRel::Page, rel_y, x: units::pt_to_emu(o.at[0]), y: units::pt_to_emu(o.at[1]), height: i as u32, ..Default::default() };
        let d = Drawing { cx: units::pt_to_emu(o.size[0]), cy: units::pt_to_emu(o.size[1]), anchor: Some(anchor), parts: Vec::new(), chart_data: None, pad: o.pad, source_xml: "".into() };
        p.insert_object(p.len(), Inline::Shape(d.into()), &Default::default());
    }
    let mut doc = Document { body: vec![Block::para(p)], ..Default::default() };
    Arc::make_mut(&mut doc.settings).compat_mode = compat.into();
    let s = Arc::make_mut(&mut doc.final_section);
    (s.page_w, s.page_h) = (12240, 15840);
    if let Some(h) = page {
        (s.page_w, s.page_h, s.margin_left, s.margin_right) = (8392, h, 2880, 2880);
        (s.margin_top, s.margin_bottom) = (1440, 1440);
    }
    let laid = Engine::new().layout(&doc);
    let at = laid.pages[0].items.iter().filter_map(|it| match it {
        Item::Shape { x, y, .. } => Some((x.round() as i32, y.round() as i32)),
        _ => None,
    });
    at.last().unwrap()
}

#[test]
fn beside_or_below() {
    for compat in [14, 15] {
        assert_eq!(second(compat, None, [A, b([220.0, 210.0], [60.0, 50.0])]), (300, 210));
        assert_eq!(second(compat, None, [A, b([220.0, 210.0], [350.0, 50.0])]), (220, 280));
        // An unwrapped one doesn't meet a wrapped one.
        let free = Obj { wrap: Wrap::None, ..b([220.0, 210.0], [60.0, 50.0]) };
        assert_eq!(second(compat, None, [A, free]), (220, 210));
        // Their effects stay clear of each other.
        let (a, c) = (Obj { pad: [4.0, 4.0, 6.0, 8.0], ..A }, Obj { pad: [4.0, 5.0, 6.0, 8.0], ..b([220.0, 210.0], [60.0, 50.0]) });
        assert_eq!(second(compat, None, [a, c]), (310, 210));
    }
}

#[test]
fn on_the_left_from_word_2013() {
    let objects = || [Obj { at: [400.0, 200.0], size: [205.0, 80.0], ..A }, b([420.0, 210.0], [60.0, 50.0])];
    assert_eq!(second(15, None, objects()), (340, 210));
    assert_eq!(second(14, None, objects()), (420, 280));
}

#[test]
fn past_the_column_only_where_it_is_too_low() {
    // From the paragraph (at 72pt), wider than what's left of the column.
    let objects = |h: f32| [Obj { at: [178.0, 14.0], size: [63.0, 94.0], ..A }, b([153.0, 14.0], [113.0, h])];
    assert_eq!(second(15, Some(5954), objects(85.0)), (241, 86));
    assert_eq!(second(14, Some(5954), objects(66.0)), (153, 180));
    assert_eq!(second(14, Some(5954), objects(85.0)), (241, 171));
    assert_eq!(second(14, Some(12000), objects(85.0)), (153, 180));
}
