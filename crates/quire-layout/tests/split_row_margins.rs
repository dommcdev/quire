//! Each part of a table row split by a page break has the row's top and bottom margins, the
//! largest of its cells'. Measured in Word.
use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

/// The rows' lines on each page (as distances from the page's margins), when a row of eight lines
/// of 10 points starts `gap` points over the bottom.
fn lines(gap: i32, least: Option<i32>) -> Vec<Vec<f32>> {
    let mut d = Document::default();
    let line = |text: &str, height: i32| {
        let mut p = Paragraph::new(text, Arc::default());
        p.props.line = Some(LineSpacing::Exact(height));
        p.props.widow_control = Some(false);
        Block::para(p)
    };
    let s = &d.final_section;
    let (top, room) = (s.margin_top as f32 / 20.0, s.page_h - s.margin_top - s.margin_bottom);
    let mut t = Table::new(1, 2, 6000, Arc::default());
    t.props.borders = None;
    t.rows[0].props.height = least.map(|h| (h * 20, HeightRule::AtLeast));
    t.rows[0].cells[0].blocks = (0..8).map(|i| line(&format!("r{i}"), 200)).collect();
    t.rows[0].cells[0].props.margins = Margins { top: Some(100), bottom: Some(60), ..Default::default() };
    t.rows[0].cells[1].blocks = vec![line("", 200)];
    t.rows[0].cells[1].props.margins = Margins { bottom: Some(200), ..Default::default() };
    d.body = vec![line("filler", room - gap * 20), Block::Table(Arc::new(t)), line("after", 200)];
    let l = Engine::new().layout(&d);
    let at = |i: &Item| match i {
        Item::Para(p) if p.layout.shaped.text.starts_with('r') || p.layout.shaped.text.starts_with("after") => Some(p.oy - top),
        _ => None,
    };
    l.pages.iter().map(|p| p.items.iter().filter_map(at).collect()).collect()
}

#[test]
fn a_split_row_keeps_its_margins_in_each_part() {
    // 5 above and 10 below: three lines need 45.
    assert_eq!(lines(44, None)[0].len(), 2);
    let pages = lines(45, None);
    assert_eq!(pages[0].len(), 3);
    // The rest starts below the top margin, and the text after below the bottom one.
    assert!((pages[1][0] - 5.0).abs() < 0.05, "{pages:?}");
    assert!((pages[1][5] - (5.0 + 50.0 + 10.0)).abs() < 0.05, "{pages:?}");
    // Not even one line fits.
    assert_eq!(lines(24, None)[0].len(), 0);
    assert_eq!(lines(25, None)[0].len(), 1);
}

#[test]
fn a_least_height_is_between_the_margins() {
    assert_eq!(lines(54, Some(40))[0].len(), 0);
    let pages = lines(55, Some(40));
    assert_eq!(pages[0].len(), 4);
    // What's left has the least height too.
    let pages = lines(75, Some(40));
    assert_eq!(pages[0].len(), 6);
    assert!((pages[1][2] - (5.0 + 40.0 + 10.0)).abs() < 0.05, "{pages:?}");
}

/// A floating table in a cell starts below the space after the paragraph before it, as does the
/// text after it.
#[test]
fn a_floating_table_in_a_cell_is_below_the_space_after() {
    let mut d = Document::default();
    let line = |text: &str, after: i32| {
        let mut p = Paragraph::new(text, Arc::default());
        p.props.line = Some(LineSpacing::Exact(200));
        p.props.space_after = Some(after);
        Block::para(p)
    };
    let mut float = Table::new(1, 1, 2000, Arc::default());
    float.props.float = Some(TableFloat { x: 0, y: 0, x_align: None, y_align: None, h_anchor: AnchorRel::Column, v_anchor: AnchorRel::Paragraph, dist: [0; 4] });
    float.rows[0].cells[0].blocks = vec![line("t", 0)];
    let mut t = Table::new(1, 1, 6000, Arc::default());
    t.rows[0].cells[0].blocks = vec![line("p", 200), Block::Table(Arc::new(float)), line("n", 0)];
    d.body = vec![Block::Table(Arc::new(t)), line("after", 0)];
    let l = Engine::new().layout(&d);
    let y = |text: &str| l.pages[0].items.iter().find_map(|i| match i {
        Item::Para(p) if p.layout.shaped.text.starts_with(text) => Some(p.oy + p.layout.lines[0].top),
        _ => None,
    }).unwrap();
    assert!((y("n") - y("p") - 20.0).abs() < 0.05, "{} {}", y("n"), y("p"));
    assert!((y("t") - y("p") - 20.0).abs() < 1.0, "{} {}", y("t"), y("p"));
}
