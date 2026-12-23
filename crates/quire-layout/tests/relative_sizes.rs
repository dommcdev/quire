//! Drawings sized as a share of the page: which margin the inside and outside ones are on each
//! page, and that the share is the size with the effects. The expected sizes are measured in Word.
use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

/// The (left, top, width, height) in points of a shape anchored at the page's corner, half of
/// `from` in size. It's stored as big as it is on an odd page, `odd`.
fn at(page: usize, mirror: bool, from: [RelSizeFrom; 2], odd: (f32, f32), pad: [f32; 4]) -> [f32; 4] {
    let mut doc = Document::default();
    let settings = Arc::make_mut(&mut doc.settings);
    (settings.compat_mode, settings.mirror_margins) = (15, mirror);
    doc.final_section = Arc::new(Section { page_w: 12240, page_h: 15840, margin_left: 3000, margin_right: 1200, margin_top: 2000, margin_bottom: 1000, ..Section::default() });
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
    let anchor = Anchor { wrap: Wrap::None, rel_x: AnchorRel::Page, rel_y: AnchorRel::Page, rel_size: from.map(|f| Some((f, 50_000))), ..Anchor::default() };
    let shape = Drawing { cx: units::pt_to_emu(odd.0), cy: units::pt_to_emu(odd.1), anchor: Some(anchor), parts: vec![part], chart_data: None, pad, source_xml: "".into() };
    let mut p = Paragraph::new("Text", Arc::default());
    p.props.page_break_before = Some(true);
    p.insert_object(0, Inline::Shape(Arc::new(shape)), &Arc::default());
    doc.body = vec![Block::para(Paragraph::new("First", Arc::default())); page - 1];
    doc.body.iter_mut().for_each(|b| if let Block::Para(p) = b { Arc::make_mut(p).props.page_break_before = Some(true) });
    doc.body.push(Block::para(p));
    let layout = Engine::new().layout(&doc);
    layout.pages[page - 1].items.iter().find_map(|i| if let Item::Shape { x, y, w, h, .. } = i { Some([*x, *y, *w, *h]) } else { None }).expect("the shape")
}

fn assert_near(got: [f32; 4], want: [f32; 4]) {
    assert!(got.iter().zip(want).all(|(a, b)| (a - b).abs() < 0.1), "got {got:?}, want {want:?}");
}

#[test]
fn shares_of_the_inside_and_outside_margins_go_by_the_page() {
    use RelSizeFrom::*;
    // Across and down, on an odd page, an even one, and an even one with mirrored margins.
    let cases = [
        ([InsideMargin, InsideMargin], (30.0, 50.0), (75.0, 25.0), (30.0, 25.0)),
        ([OutsideMargin, OutsideMargin], (75.0, 50.0), (30.0, 25.0), (75.0, 25.0)),
        ([LeftMargin, TopMargin], (75.0, 50.0), (75.0, 50.0), (30.0, 50.0)),
        ([RightMargin, BottomMargin], (30.0, 25.0), (30.0, 25.0), (75.0, 25.0)),
        ([Margin, Page], (201.0, 396.0), (201.0, 396.0), (201.0, 396.0)),
    ];
    for (from, odd, even, mirrored) in cases {
        let half = |size: f32, start, end, down: bool| from[down as usize].length(size, start, end, down, false) / 2.0;
        assert_eq!((half(612.0, 150.0, 60.0, false), half(792.0, 100.0, 50.0, true)), odd, "{from:?}");
        for (page, mirror, (w, h)) in [(1, false, odd), (1, true, odd), (2, false, even), (2, true, mirrored)] {
            assert_near(at(page, mirror, from, odd, [0.0; 4]), [0.0, 0.0, w, h]);
        }
    }
}

#[test]
fn a_share_includes_the_effects() {
    let pad = [5.0, 2.0, 10.0, 7.0];
    assert_near(at(1, false, [RelSizeFrom::Page; 2], (306.0, 396.0), pad), [5.0, 2.0, 291.0, 387.0]);
    // On an even page the margin is as much bigger, not the effects.
    assert_near(at(2, false, [RelSizeFrom::InsideMargin; 2], (30.0, 50.0), pad), [5.0, 2.0, 60.0, 16.0]);
}
