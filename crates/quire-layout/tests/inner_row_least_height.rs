//! A page break in a row, with a least height, of a table in a cell: the height stays whole on the
//! first page, but lines that only start in it can go on; before Word 2013 the first row in a cell
//! parts anywhere. What's left has the least height again. Measured in Word.
use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

fn line(text: &str, height: i32) -> Block {
    let mut p = Paragraph::new(text, Arc::default());
    p.props.line = Some(LineSpacing::Exact(height));
    p.props.widow_control = Some(false);
    Block::para(p)
}

/// A table of rows with that least height and content.
fn table(rows: Vec<(i32, Vec<Block>)>, margin: i32) -> Block {
    let mut t = Table::new(rows.len(), 1, 4000, Arc::default());
    t.props.borders = None;
    for (row, (least, blocks)) in t.rows.iter_mut().zip(rows) {
        row.props.height = (least > 0).then_some((least * 20, HeightRule::AtLeast));
        row.cells[0].props.margins = Margins { top: Some(margin * 20), bottom: Some(margin * 20), ..Default::default() };
        row.cells[0].blocks = blocks;
    }
    Block::Table(Arc::new(t))
}

fn text(lines: usize) -> Vec<Block> {
    (0..lines).map(|_| line("r", 200)).collect()
}

/// `inner` in as many more tables as `least` has heights, from the inside out.
fn nested(mut inner: Block, least: &[i32]) -> Block {
    for &h in least {
        inner = table(vec![(h, vec![inner, line("", 200)])], 0);
    }
    inner
}

/// How many lines are on the page `t` starts on, `gap` points over its bottom, and where the
/// lines on the next and what's after the table are.
fn parts(compat: u8, gap: i32, t: Block) -> (usize, Vec<f32>) {
    let mut d = Document::default();
    Arc::make_mut(&mut d.settings).compat_mode = compat;
    let s = &d.final_section;
    let (top, room) = (s.margin_top as f32 / 20.0, s.page_h - s.margin_top - s.margin_bottom);
    d.body = vec![line("filler", room - gap * 20), t, line("after", 200)];
    let l = Engine::new().layout(&d);
    let at = |i: &Item| match i {
        Item::Para(p) if p.layout.shaped.text.starts_with('r') || p.layout.shaped.text.starts_with("after") => Some((p.oy - top).round()),
        _ => None,
    };
    let pages: Vec<Vec<f32>> = l.pages.iter().map(|p| p.items.iter().filter_map(at).collect()).collect();
    (pages[0].len(), pages[1].clone())
}

#[test]
fn a_line_that_only_starts_in_the_least_height_can_go_on() {
    for deep in [&[0][..], &[15, 0], &[15, 15, 0]] {
        let on_first = |gap, margin| parts(15, gap, nested(table(vec![(15, text(5))], margin), deep)).0;
        assert_eq!([14, 16, 19, 21, 31].map(|gap| on_first(gap, 0)), [0, 1, 1, 2, 3]);
        assert_eq!([16, 19, 21, 24].map(|gap| on_first(gap, 2)), [0, 1, 1, 2]);
    }
    let in_text = |gap| parts(15, gap, table(vec![(15, text(5))], 0)).0;
    assert_eq!([14, 16, 19, 21].map(in_text), [0, 1, 1, 2]);
}

#[test]
fn before_word_2013_the_first_row_in_a_cell_parts_in_its_least_height() {
    for compat in [12, 14] {
        let on_first = |gap| parts(compat, gap, nested(table(vec![(25, text(5))], 0), &[15, 0])).0;
        assert_eq!([9, 11, 19, 21, 31].map(on_first), [0, 1, 1, 2, 3]);
        // Not the rows after it, nor one after text.
        let rows = |gap| parts(compat, gap, nested(table(vec![(40, text(1)), (40, text(1)), (40, text(1))], 0), &[0]));
        assert_eq!(rows(28), (1, vec![0.0, 40.0, 80.0]));
        assert_eq!(rows(72), (1, vec![0.0, 40.0, 80.0]));
        let after_text = table(vec![(0, vec![line("r", 200), table(vec![(25, text(1))], 0), line("", 200)])], 0);
        assert_eq!(parts(compat, 32, after_text).0, 1);
    }
}

#[test]
fn whats_left_of_an_inner_row_has_its_least_height_again() {
    let rows = |gap| parts(15, gap, nested(table(vec![(25, text(4)), (25, text(2))], 0), &[0]));
    assert_eq!(rows(28), (2, vec![0.0, 10.0, 25.0, 35.0, 50.0]));
    assert_eq!(rows(32), (3, vec![0.0, 25.0, 35.0, 50.0]));
}

#[test]
fn a_least_height_takes_in_the_margins_of_the_rows_in_it() {
    for deep in [&[60][..], &[60, 0]] {
        let rows = |gap| parts(15, gap, nested(table(vec![(0, text(8))], 3), deep));
        assert_eq!(rows(62), (5, vec![3.0, 13.0, 23.0, 60.0]));
        assert_eq!(rows(78), (7, vec![3.0, 60.0]));
    }
}
