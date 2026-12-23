//! A page break parts the rows of a table in a cell as it does those of one in the text: a row's
//! least height stays whole, and each part has the row's margins. Measured in Word.
use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

/// The lines on each page (as distances from the page's margins) of an inner table with `rows` of
/// that many 10 point lines, in a table starting `gap` points over the bottom.
fn lines(gap: i32, rows: &[usize], props: RowProps, margins: Margins) -> Vec<Vec<f32>> {
    lines_in(15, gap, rows, props, margins)
}

fn lines_in(compat: u8, gap: i32, rows: &[usize], props: RowProps, margins: Margins) -> Vec<Vec<f32>> {
    let mut d = Document::default();
    Arc::make_mut(&mut d.settings).compat_mode = compat;
    let line = |text: &str, height: i32| {
        let mut p = Paragraph::new(text, Arc::default());
        p.props.line = Some(LineSpacing::Exact(height));
        p.props.widow_control = Some(false);
        Block::para(p)
    };
    let s = &d.final_section;
    let (top, room) = (s.margin_top as f32 / 20.0, s.page_h - s.margin_top - s.margin_bottom);
    let mut inner = Table::new(rows.len(), 1, 2000, Arc::default());
    inner.props.borders = None;
    let mut first = true;
    for (row, n) in inner.rows.iter_mut().zip(rows) {
        row.props = RowProps { header: props.header && first, ..props.clone() };
        first = false;
        row.cells[0].props.margins = margins.clone();
        row.cells[0].blocks = (0..*n).map(|_| line("r", 200)).collect();
    }
    let mut t = Table::new(1, 1, 6000, Arc::default());
    t.props.borders = None;
    t.rows[0].cells[0].blocks = vec![Block::Table(Arc::new(inner)), line("", 200)];
    d.body = vec![line("filler", room - gap * 20), Block::Table(Arc::new(t)), line("after", 200)];
    let l = Engine::new().layout(&d);
    let at = |i: &Item| match i {
        Item::Para(p) if p.layout.shaped.text.starts_with('r') || p.layout.shaped.text.starts_with("after") => Some(p.oy - top),
        _ => None,
    };
    l.pages.iter().map(|p| p.items.iter().filter_map(at).collect()).collect()
}

fn near(a: &[f32], b: &[f32]) {
    assert!(a.len() == b.len() && a.iter().zip(b).all(|(a, b)| (a - b).abs() < 0.05), "{a:?} {b:?}");
}

#[test]
fn an_inner_rows_least_height_is_not_parted() {
    let least = RowProps { height: Some((800, HeightRule::AtLeast)), ..Default::default() };
    assert_eq!(lines(79, &[1; 4], least.clone(), Margins::default())[0].len(), 1);
    let pages = lines(81, &[1; 4], least, Margins::default());
    assert_eq!(pages[0].len(), 2);
    near(&pages[1], &[0.0, 40.0, 80.0]);
}

#[test]
fn an_inner_row_that_cant_split_stays_whole() {
    let whole = RowProps { cant_split: true, ..Default::default() };
    let pages = lines(55, &[3, 3], whole, Margins::default());
    assert_eq!(pages[0].len(), 3);
    near(&pages[1], &[0.0, 10.0, 20.0, 30.0]);
    assert_eq!(lines(55, &[3, 3], RowProps::default(), Margins::default())[0].len(), 5);
}

#[test]
fn each_part_of_an_inner_row_has_its_margins() {
    let margins = Margins { top: Some(100), bottom: Some(200), ..Default::default() };
    assert_eq!(lines(34, &[3, 3], RowProps::default(), margins.clone())[0].len(), 1);
    let pages = lines(36, &[3, 3], RowProps::default(), margins);
    assert_eq!(pages[0].len(), 2);
    // The rest of the first row, then the second.
    near(&pages[1], &[5.0, 30.0, 40.0, 50.0, 70.0]);
}

#[test]
fn an_inner_header_row_is_whole_and_stays_with_the_next_from_word_2013_on() {
    let header = RowProps { header: true, ..Default::default() };
    let on_first = |compat, gap, rows: &[usize]| lines_in(compat, gap, rows, header.clone(), Margins::default())[0].len();
    assert_eq!(on_first(12, 25, &[3, 1]), 0);
    assert_eq!(on_first(12, 35, &[3, 1]), 3);
    assert_eq!(on_first(15, 35, &[3, 1]), 0);
    assert_eq!(on_first(15, 45, &[3, 2]), 4);
}
