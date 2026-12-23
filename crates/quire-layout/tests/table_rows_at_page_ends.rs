//! Which rows of a table split at the end of a page, and what moves to the next page together
//! (all measured in Word).

use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

fn para(text: &str, line: f32) -> Paragraph {
    let mut p = Paragraph::new(text, Arc::default());
    let line = Some(LineSpacing::Exact((line * 20.0) as i32));
    p.props = ParaProps { line, space_before: Some(0), space_after: Some(0), ..Default::default() };
    p
}

/// A page of 275.55pt of body with a paragraph that leaves `room` points, then `body`.
fn layout(room: f32, mode: u8, body: Vec<Block>) -> DocLayout {
    let mut doc = Document::default();
    Arc::make_mut(&mut doc.settings).compat_mode = mode;
    let s = Arc::make_mut(&mut doc.final_section);
    (s.page_w, s.page_h) = (11906, 8391);
    (s.margin_top, s.margin_bottom, s.margin_left, s.margin_right) = (1440, 1440, 1440, 1440);
    doc.body = vec![Block::para(para("filler", 275.55 - room))];
    doc.body.extend(body);
    Engine::new().layout(&doc)
}

/// How many lines, besides the filler, each page has.
fn lines(layout: &DocLayout) -> Vec<usize> {
    let count = |p: &Page| p.items.iter().map(|it| if let Item::Para(p) = it { p.lines.len() } else { 0 }).sum::<usize>();
    let mut n: Vec<_> = layout.pages.iter().map(count).collect();
    n[0] -= 1;
    n
}

fn table(rows: Vec<Vec<Paragraph>>, height: Option<(i32, HeightRule)>) -> Table {
    let mut t = Table::new(rows.len(), 1, 9016, Arc::default());
    t.props.borders = None;
    for (row, paras) in t.rows.iter_mut().zip(rows) {
        row.props.height = height;
        row.cells[0].blocks = paras.into_iter().map(Block::para).collect();
    }
    t
}

fn row(paras: Vec<Paragraph>, height: Option<(i32, HeightRule)>) -> Vec<Block> {
    vec![Block::Table(Arc::new(table(vec![paras], height)))]
}

#[test]
fn a_row_splits_if_its_least_height_fits() {
    let four = || (0..4).map(|_| para("x", 15.0)).collect::<Vec<_>>();
    assert_eq!(lines(&layout(50.0, 15, row(four(), None))), [3, 1]);
    assert_eq!(lines(&layout(50.0, 15, row(four(), Some((800, HeightRule::AtLeast))))), [3, 1]);
    assert_eq!(lines(&layout(50.0, 15, row(four(), Some((1100, HeightRule::AtLeast))))), [0, 4]);
    assert_eq!(lines(&layout(50.0, 15, row(four(), Some((1100, HeightRule::Exact))))), [0, 4]);
    // The rest of the row has the least height too.
    let split = layout(50.0, 15, row(four(), Some((800, HeightRule::AtLeast))));
    let rest = &split.tables[1];
    assert!((rest.bottom - rest.top - 40.0).abs() < 0.1, "{} high", rest.bottom - rest.top);
}

#[test]
fn a_cells_last_line_keeps_its_space_after() {
    let mut last = para("x", 15.0);
    last.props.space_after = Some(400);
    assert_eq!(lines(&layout(35.0, 15, row(vec![para("x", 15.0), last.clone()], None))), [1, 1]);
    assert_eq!(lines(&layout(35.0, 15, row(vec![last], None))), [1]);
    let mut long = para("x", 15.0);
    long.props.space_after = Some(500);
    assert_eq!(lines(&layout(35.0, 15, row(vec![long], None))), [0, 1]);
}

#[test]
fn widow_control_and_keep_lines_hold_in_cells_from_word_2013_on() {
    let text = "x\nx\nx\nx";
    for (room, new, old) in [(20.0, [0, 4], [1, 3]), (35.0, [2, 2], [2, 2]), (50.0, [2, 2], [3, 1])] {
        assert_eq!(lines(&layout(room, 15, row(vec![para(text, 15.0)], None))), new, "{room}");
        assert_eq!(lines(&layout(room, 14, row(vec![para(text, 15.0)], None))), old, "{room}");
    }
    let mut kept = para(text, 15.0);
    kept.props.keep_lines = Some(true);
    assert_eq!(lines(&layout(35.0, 15, row(vec![kept], None))), [0, 4]);
}

#[test]
fn keep_with_next_reaches_into_tables() {
    let kept = |on: bool| {
        let mut p = para("x", 15.0);
        p.props.keep_next = Some(on);
        p
    };
    for mode in [14, 15] {
        // A heading stays with the table's first row.
        let t = |rows: &[bool]| Block::Table(Arc::new(table(rows.iter().map(|&k| vec![kept(k)]).collect(), None)));
        assert_eq!(lines(&layout(20.0, mode, vec![Block::para(kept(false)), t(&[false, false])])), [1, 2]);
        assert_eq!(lines(&layout(20.0, mode, vec![Block::para(kept(true)), t(&[false, false])])), [0, 3]);
        // A row whose first paragraph is kept with the next stays with the next row.
        assert_eq!(lines(&layout(35.0, mode, vec![t(&[false, false, false])])), [2, 1]);
        assert_eq!(lines(&layout(35.0, mode, vec![t(&[false, true, false])])), [1, 2]);
        // The last one stays with the paragraph after the table.
        assert_eq!(lines(&layout(35.0, mode, vec![t(&[false, true]), Block::para(kept(false))])), [1, 2]);
    }
}
