//! A wrapped object offset from the column or paragraph is kept on the page before Word 2013, and
//! one offset from a paragraph in the text area from then on; objects in hidden text don't show
//! (measured in Word).

use quire_layout::{Engine, Item};
use quire_model::*;

/// Where a 100×60pt shape goes, `x` and `y` points from the column and paragraph, which starts at
/// (72, 72) on a Letter page.
fn placed(compat: u8, wrap: Wrap, x: f32, y: f32, pad: f32, hidden: bool) -> Option<(f32, f32)> {
    let anchor = Anchor { wrap, rel_x: AnchorRel::Column, rel_y: AnchorRel::Paragraph, x: units::pt_to_emu(x), y: units::pt_to_emu(y), ..Default::default() };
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
    let d = Drawing { cx: units::pt_to_emu(100.0), cy: units::pt_to_emu(60.0), anchor: Some(anchor), parts: vec![part], chart_data: None, pad: [pad; 4], source_xml: "<wps:wsp".into() };
    let mut p = Paragraph::default();
    p.insert_object(0, Inline::Shape(d.into()), &CharProps { hidden: Some(hidden), ..Default::default() }.into());
    let mut doc = Document { body: vec![Block::para(p)], ..Default::default() };
    std::sync::Arc::make_mut(&mut doc.settings).compat_mode = compat.into();
    let s = std::sync::Arc::make_mut(&mut doc.final_section);
    (s.page_w, s.page_h) = (12240, 15840);
    let laid = Engine::new().layout(&doc);
    laid.pages[0].items.iter().find_map(|it| match it {
        Item::Shape { x, y, .. } => Some((x.round(), y.round())),
        _ => None,
    })
}

#[test]
fn before_word_2013_on_the_page() {
    let at = |x, y| placed(14, Wrap::Square, x, y, 0.0, false).unwrap();
    assert_eq!(at(-40.0, -40.0), (32.0, 32.0));
    assert_eq!(at(-92.0, -92.0), (0.0, 0.0));
    assert_eq!(at(700.0, 680.0), (512.0, 732.0));
    // Its effects stay on it too.
    assert_eq!(placed(14, Wrap::Square, -92.0, -92.0, 10.0, false), Some((10.0, 10.0)));
}

#[test]
fn from_word_2013_in_the_text_area_vertically() {
    let at = |x, y| placed(15, Wrap::Square, x, y, 0.0, false).unwrap();
    assert_eq!(at(-92.0, -10.0), (-20.0, 72.0));
    assert_eq!(at(0.0, 680.0), (72.0, 660.0));
}

#[test]
fn unwrapped_anywhere() {
    for compat in [14, 15] {
        assert_eq!(placed(compat, Wrap::None, -92.0, -92.0, 0.0, false), Some((-20.0, -20.0)));
    }
}

#[test]
fn hidden() {
    assert_eq!(placed(15, Wrap::Square, 0.0, 0.0, 0.0, true), None);
}
