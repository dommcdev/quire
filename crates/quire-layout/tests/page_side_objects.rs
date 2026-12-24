//! Where objects aligned to a side of the page are (measured in Word).
use quire_layout::*;
use quire_model::*;
use std::sync::Arc;

/// The left and right of a shape `w`×10 points large on a page of 612pt with margins of 70 and 90.
fn place(compat: u8, rel_x: AnchorRel, align: PosAlign, w: f32) -> [i32; 2] {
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
    let anchor = Anchor { wrap: Wrap::None, rel_x, align_x: Some(align), ..Default::default() };
    let d = Drawing { cx: units::pt_to_emu(w), cy: units::pt_to_emu(10.0), anchor: Some(anchor), parts: vec![part], chart_data: None, pad: [0.0; 4], source_xml: "<w:drawing/>".into() };
    let mut p = Paragraph::default();
    p.insert_object(0, Inline::Shape(Arc::new(d)), &Arc::default());
    let mut doc = Document { body: vec![Block::para(p)], ..Default::default() };
    Arc::make_mut(&mut doc.settings).compat_mode = compat;
    let s = Arc::make_mut(&mut doc.final_section);
    (s.page_w, s.margin_left, s.margin_right) = (12_240, 1400, 1800);
    let page = Engine::new().layout(&doc).pages[0].clone();
    page.items.iter().find_map(|i| if let Item::Shape { x, w, .. } = i { Some([x.round() as i32, (x + w).round() as i32]) } else { None }).expect("the shape")
}

#[test]
fn before_word_2013_one_that_fits_in_the_margin_is_beside_the_text() {
    use {AnchorRel::*, PosAlign::*};
    assert_eq!(place(14, Page, Start, 20.0), [50, 70]);
    assert_eq!(place(14, Page, End, 20.0), [522, 542]);
    assert_eq!(place(15, Page, Start, 20.0), [0, 20]);
    assert_eq!(place(15, Page, End, 20.0), [592, 612]);
    // Wider ones reach the page's edge.
    assert_eq!(place(14, Page, Start, 80.0), [0, 80]);
    assert_eq!(place(14, Page, End, 100.0), [512, 612]);
    // So do those aligned otherwise.
    assert_eq!(place(14, Page, Inside, 20.0), [0, 20]);
    assert_eq!(place(14, EndMargin, End, 20.0), [592, 612]);
}
