//! Text beside a float that goes on to the next page, and a float running past the page's end.
//! Measured in Word.
use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

const EMU: i64 = 12_700;

/// Adds a 150 × 50pt shape anchored at `at`, `y` down from `rel`.
fn anchor(p: &mut Paragraph, at: usize, rel: AnchorRel, y: i64, wrap: Wrap) {
    let a = Anchor { wrap, rel_x: AnchorRel::Column, rel_y: rel, y: y * EMU, layout_in_cell: true, allow_overlap: true, ..Default::default() };
    let shape = Drawing { cx: 150 * EMU, cy: 50 * EMU, anchor: Some(a), parts: Vec::new(), chart_data: None, pad: [0.0; 4], source_xml: "".into() };
    p.insert_object(at, Inline::Shape(Arc::new(shape)), &Arc::default());
}

fn para(text: &str) -> Paragraph {
    let mut p = Paragraph::new(text, Arc::default());
    p.props.line = Some(LineSpacing::Exact(300)); // 15pt
    p.props.space_after = Some(0);
    p
}

fn lay(body: Vec<Paragraph>) -> DocLayout {
    let mut d = Document { body: body.into_iter().map(Block::para).collect(), ..Default::default() };
    let s = Arc::make_mut(&mut d.final_section);
    (s.page_w, s.page_h) = (12240, 15840);
    (s.margin_left, s.margin_right, s.margin_top, s.margin_bottom) = (1440, 1440, 1440, 1440);
    Engine::new().layout(&d)
}

fn shapes(l: &DocLayout) -> Vec<(usize, f32)> {
    let of = |(n, p): (usize, &Page)| p.items.iter().filter_map(|i| if let Item::Shape { y, .. } = i { Some((n, y.round())) } else { None }).collect::<Vec<_>>();
    l.pages.iter().enumerate().flat_map(of).collect()
}

#[test]
fn what_goes_on_past_a_page_with_a_float_is_broken_again_without_it() {
    // Forty lines of 15pt, then a paragraph with the shape beside its first lines, which are the
    // last ones of the page.
    let text = "lorem ipsum dolor sit amet ".repeat(30);
    let mut p = para(text.trim_end());
    anchor(&mut p, 0, AnchorRel::Paragraph, 0, Wrap::Square);
    let mut body: Vec<Paragraph> = (0..39).map(|_| para("one")).collect();
    body.push(p);
    let l = lay(body);
    let part = |n: usize| l.pages[n].items.iter().rev().find_map(|i| if let Item::Para(pp) = i { Some(pp.clone()) } else { None }).unwrap();
    let (first, rest) = (part(0), part(1));
    let last = &first.layout.lines[first.lines.end as usize - 1];
    assert!(last.left > 100.0, "the page's last line is beside the shape");
    let lines = &rest.layout.lines[rest.lines.start as usize..];
    assert_eq!(lines[0].bytes.start, last.bytes.end, "no text is lost or repeated");
    let full = |l: &LineBox| l.left < 1.0 && l.right > 468.0 - 40.0;
    assert!(lines[..lines.len() - 1].iter().all(full), "every line but the last is full");
}

#[test]
fn before_word_2013_a_shape_running_past_the_page_stays() {
    let page = |mode: u32| {
        let mut p = para("anchor");
        anchor(&mut p, 0, AnchorRel::Paragraph, 0, Wrap::Square);
        let mut body: Vec<Paragraph> = (0..40).map(|_| para("one")).collect();
        body.push(p);
        let mut d = Document { body: body.into_iter().map(Block::para).collect(), ..Default::default() };
        Arc::make_mut(&mut d.settings).compat_mode = mode as _;
        let s = Arc::make_mut(&mut d.final_section);
        (s.page_w, s.page_h) = (12240, 15840);
        (s.margin_left, s.margin_right, s.margin_top, s.margin_bottom) = (1440, 1440, 1440, 1440);
        shapes(&Engine::new().layout(&d))[0].0
    };
    assert_eq!((page(12), page(15)), (0, 1));
}
