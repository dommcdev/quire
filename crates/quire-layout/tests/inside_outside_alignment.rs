//! `inside` and `outside` are a side of the page that depends on its number: left and top on odd
//! pages for `inside`, right and bottom on even ones, with or without mirrored margins. Measured in
//! Word on a Letter page with margins 120 (left), 50 (right), 72 (top) and 100pt (bottom).
use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

/// Where a 30 × 12pt drawing lands on pages 1 and 2.
fn placed(x: (AnchorRel, Option<PosAlign>), y: (AnchorRel, Option<PosAlign>)) -> [(f32, f32); 2] {
    let page = |brk: bool| {
        let anchor = Anchor { wrap: Wrap::None, rel_x: x.0, align_x: x.1, x: 127_000, rel_y: y.0, align_y: y.1, y: 127_000, layout_in_cell: true, ..Default::default() };
        let shape = Drawing { cx: 30 * 12_700, cy: 12 * 12_700, anchor: Some(anchor), parts: Vec::new(), chart_data: None, pad: [0.0; 4], source_xml: "".into() };
        let mut p = Paragraph::new("x", Arc::default());
        p.insert_object(0, Inline::Shape(Arc::new(shape)), &Arc::default());
        p.props.page_break_before = Some(brk);
        Block::para(p)
    };
    let mut d = Document { body: vec![page(false), page(true)], ..Default::default() };
    let s = Arc::make_mut(&mut d.final_section);
    (s.page_w, s.page_h) = (12240, 15840);
    (s.margin_left, s.margin_right, s.margin_top, s.margin_bottom) = (2400, 1000, 1440, 2000);
    let l = Engine::new().layout(&d);
    [0, 1].map(|n: usize| l.pages[n].items.iter().find_map(|i| if let Item::Shape { x, y, .. } = i { Some((*x, *y)) } else { None }).expect("the drawing"))
}

#[test]
fn inside_and_outside_swap_sides_on_even_pages() {
    use AnchorRel::*;
    use PosAlign::*;
    let v = (Page, None);
    for (rel, align, word) in [
        (Page, Some(Inside), [0.0, 582.0]),
        (Page, Some(Outside), [582.0, 0.0]),
        (Margin, Some(Inside), [120.0, 532.0]),
        (Column, Some(Outside), [532.0, 120.0]),
        (StartMargin, Some(Inside), [0.0, 90.0]),
        (InsideMargin, Some(Start), [0.0, 562.0]),
        (InsideMargin, None, [10.0, 572.0]),
        (InsideMargin, Some(Outside), [90.0, 562.0]),
        (OutsideMargin, Some(Center), [572.0, 45.0]),
        (Page, Some(End), [582.0, 582.0]),
    ] {
        assert_eq!(placed((rel, align), v).map(|p| p.0.round()), word, "{rel:?} {align:?}");
    }
    // Against the page's own top and bottom they stay 18pt in.
    let h = (Page, None);
    for (rel, align, word) in [
        (Page, Some(Inside), [18.0, 762.0]),
        (Page, Some(Outside), [762.0, 18.0]),
        (Page, Some(Start), [0.0, 0.0]),
        (Margin, Some(Inside), [72.0, 680.0]),
        (StartMargin, Some(Outside), [60.0, 0.0]),
        (OutsideMargin, None, [702.0, 10.0]),
    ] {
        assert_eq!(placed(h, (rel, align)).map(|p| p.1.round()), word, "vertically {rel:?} {align:?}");
    }
}
