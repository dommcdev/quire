//! Text wraps around a float wherever its anchor is on the page: the paragraphs above the anchor
//! too, with the float staying where it was. Where that would push the anchor off the page, the
//! page stays unwrapped and the anchor goes to the next one (measured in Word).
use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

const TEXT: &str = "Lorem ipsum dolor sit amet, consectetur adipiscing elit, sed do eiusmod tempor incididunt ut labore et dolore magna aliqua. Ut enim ad minim veniam, quis nostrud exercitation ullamco laboris nisi ut aliquip.";

/// `above` paragraphs, one with a 150pt wide `h` tall shape at the left edge, and one more.
fn doc(above: usize, rel_y: AnchorRel, y: f32, h: f32, compat: u32, line: LineSpacing) -> Document {
    let para = |text: &str| {
        let mut p = Paragraph::new(text, Arc::default());
        p.props.line = Some(line);
        p.props.space_after = Some(0);
        p
    };
    let mut body: Vec<Block> = (0..above).map(|_| Block::para(para(TEXT))).collect();
    let anchor = Anchor { wrap: Wrap::Square, rel_x: AnchorRel::Column, rel_y, y: units::pt_to_emu(y), layout_in_cell: true, ..Default::default() };
    let shape = Drawing { cx: units::pt_to_emu(150.0), cy: units::pt_to_emu(h), anchor: Some(anchor), parts: Vec::new(), chart_data: None, pad: [0.0; 4], source_xml: "".into() };
    let mut p = para("anchor");
    p.insert_object(0, Inline::Shape(Arc::new(shape)), &Arc::default());
    body.push(Block::para(p));
    body.push(Block::para(para("after")));
    let mut d = Document { body, ..Default::default() };
    Arc::make_mut(&mut d.settings).compat_mode = compat as _;
    let s = Arc::make_mut(&mut d.final_section);
    (s.page_w, s.page_h) = (12240, 15840);
    (s.margin_left, s.margin_right, s.margin_top, s.margin_bottom) = (1440, 1440, 1440, 1440);
    d
}

/// Per page: the top of each line and whether it starts right of the shape, and the shape's top.
fn placed(d: &Document) -> Vec<(Vec<(u32, f32, bool)>, Option<f32>)> {
    let l = Engine::new().layout(d);
    l.pages
        .iter()
        .map(|p| {
            let mut lines = Vec::new();
            let mut shape = None;
            for it in &p.items {
                match it {
                    Item::Para(pp) => lines.extend(pp.layout.lines[pp.lines.start as usize..pp.lines.end as usize].iter().map(|l| (pp.path[0], pp.oy + l.top, l.left > 100.0))),
                    Item::Shape { y, .. } => shape = Some(*y),
                    _ => {}
                }
            }
            (lines, shape)
        })
        .collect()
}

#[test]
fn text_above_the_anchor_wraps_too() {
    let exact = LineSpacing::Exact(300); // 15pt
    for (rel, y) in [(AnchorRel::Page, 95.0), (AnchorRel::Margin, 23.0)] {
        let pages = placed(&doc(6, rel, y, 40.0, 15, exact));
        assert_eq!(pages[0].1, Some(95.0));
        for &(_, top, beside) in &pages[0].0 {
            assert_eq!(beside, top + 15.0 > 95.0 && top < 135.0, "{rel:?} line at {top}");
        }
        assert_eq!(pages[0].0.iter().filter(|l| l.2).count(), 4);
    }
}

#[test]
fn a_float_above_its_paragraph_stays_where_it_was() {
    let exact = LineSpacing::Exact(300);
    let plain = placed(&doc(6, AnchorRel::Paragraph, 0.0, 140.0, 15, exact));
    let raised = placed(&doc(6, AnchorRel::Paragraph, -160.0, 140.0, 15, exact));
    let anchor = |p: &[(Vec<(u32, f32, bool)>, Option<f32>)]| p[0].0.iter().find(|l| l.0 == 6).unwrap().1;
    assert_eq!(raised[0].1, Some(anchor(&plain) - 160.0));
    assert!(anchor(&raised) > anchor(&plain), "the text above got longer");
    assert!(raised[0].0.iter().any(|l| l.0 < 6 && l.2));
}

#[test]
fn an_anchor_the_wrapping_would_push_off_the_page_leaves_it() {
    // As many paragraphs as leave a line or two for the anchor, and a shape down most of the page.
    let exact = LineSpacing::Exact(300);
    let per = placed(&doc(1, AnchorRel::Page, 700.0, 1.0, 15, exact))[0].0.iter().filter(|l| l.0 == 0).count();
    let above = 42 / per;
    let pages = placed(&doc(above, AnchorRel::Page, 100.0, 500.0, 15, exact));
    assert!(pages[0].1.is_none() && pages[0].0.iter().all(|l| !l.2), "page 1 is as without the shape");
    assert_eq!(pages[1].1, Some(100.0));
    assert_eq!(pages[1].0[0].0 as usize, above);
}

#[test]
fn from_word_2013_a_lines_leading_may_run_into_a_float() {
    // Double spacing: the second line's text ends well above the shape, its leading doesn't.
    let double = LineSpacing::Multiple(2.0);
    let plain = placed(&doc(3, AnchorRel::Page, 600.0, 1.0, 15, double));
    let third = plain[0].0[2].1;
    for (compat, beside) in [(14, true), (15, false)] {
        let pages = placed(&doc(3, AnchorRel::Page, third - 3.0, 10.0, compat, double));
        assert_eq!(pages[0].0[1].2, beside, "mode {compat}");
        assert!(pages[0].0[2].2);
    }
}
