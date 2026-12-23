//! A floating object goes on the page of the line it's anchored in, not the paragraph's first
//! page, and counts for the height of a vertically aligned page. Measured in Word.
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

fn lay(body: Vec<Paragraph>, v_align: Option<&str>) -> DocLayout {
    let mut d = Document { body: body.into_iter().map(Block::para).collect(), ..Default::default() };
    let s = Arc::make_mut(&mut d.final_section);
    (s.page_w, s.page_h) = (12240, 15840);
    (s.margin_left, s.margin_right, s.margin_top, s.margin_bottom) = (1440, 1440, 1440, 1440);
    s.extra = v_align.map(|v| format!("<w:vAlign w:val=\"{v}\"/>").into());
    Engine::new().layout(&d)
}

fn shapes(l: &DocLayout) -> Vec<(usize, f32)> {
    let of = |(n, p): (usize, &Page)| p.items.iter().filter_map(|i| if let Item::Shape { y, .. } = i { Some((n, y.round())) } else { None }).collect::<Vec<_>>();
    l.pages.iter().enumerate().flat_map(of).collect()
}

/// Per page: the top of each line, and whether it starts right of the shape.
fn lines(p: &Page) -> Vec<(f32, bool)> {
    let of = |pp: &ParaPlace| pp.layout.lines[pp.lines.start as usize..pp.lines.end as usize].iter().map(|l| ((pp.oy + l.top).round(), l.left > 100.0)).collect::<Vec<_>>();
    p.items.iter().flat_map(|i| if let Item::Para(pp) = i { of(pp) } else { Vec::new() }).collect()
}

#[test]
fn after_a_page_break_it_is_on_the_next_page() {
    // Whether against the page or the paragraph, whose part on the page starts at its top.
    for (rel, y, top) in [(AnchorRel::Page, 84, 84.0), (AnchorRel::Paragraph, 12, 84.0)] {
        let mut p = para("before\u{c}after");
        anchor(&mut p, "before\u{c}".len(), rel, y, Wrap::Square);
        let l = lay(vec![para("one"), p, para("two"), para("three"), para("four"), para("five")], None);
        assert_eq!(shapes(&l), [(1, top)], "{rel:?}");
        assert!(lines(&l.pages[0]).iter().all(|l| !l.1), "page 1 wraps nothing");
        for (y, beside) in lines(&l.pages[1]) {
            assert_eq!(beside, y + 15.0 > top && y < top + 50.0, "{rel:?} line at {y}");
        }
    }
}

#[test]
fn it_follows_its_line_when_the_paragraph_runs_over() {
    let text = "lorem ipsum dolor sit amet ".repeat(400);
    let mut p = para(&text);
    anchor(&mut p, text.len() - 60, AnchorRel::Page, 100, Wrap::Square);
    let l = lay(vec![p], None);
    assert_eq!(shapes(&l), [(l.pages.len() - 1, 100.0)]);
    assert!(lines(&l.pages[0]).iter().all(|l| !l.1));
    assert!(lines(l.pages.last().unwrap()).iter().any(|l| l.1));
}

#[test]
fn only_floats_after_a_page_break_stay_on_its_line() {
    let mut p = para("before\u{c}");
    anchor(&mut p, "before\u{c}".len(), AnchorRel::Page, 300, Wrap::None);
    let l = lay(vec![p, para("next")], None);
    assert_eq!(shapes(&l), [(0, 300.0)]);
    assert_eq!(lines(&l.pages[1]), [(72.0, false)], "no empty line above the next paragraph");
}

#[test]
fn a_vertically_aligned_page_counts_floats_and_space_after() {
    let tops = |v: &str, float: Option<(i64, Wrap)>, after: i32| {
        let mut p = para("one");
        p.props.space_after = Some(after);
        if let Some((y, wrap)) = float {
            anchor(&mut p, 0, AnchorRel::Page, y, wrap);
        }
        lines(&lay(vec![p], Some(v)).pages[0])[0].0
    };
    assert_eq!(tops("bottom", None, 0), 705.0);
    assert_eq!(tops("bottom", None, 400), 685.0);
    // The object ends at 450 of 720.
    assert_eq!(tops("bottom", Some((400, Wrap::TopBottom)), 0), 72.0 + 270.0);
    assert_eq!(tops("center", Some((400, Wrap::None)), 0), 72.0 + 135.0);
    // Past the bottom margin nothing moves.
    assert_eq!(tops("center", Some((700, Wrap::None)), 0), 72.0);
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
    let l = lay(body, None);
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
