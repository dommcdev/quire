//! A floating table in a cell has its edges by the cell's text, or for the page by the cell's edges, and
//! ends within the cell; an empty last paragraph after it takes no room below it (measured in Word).

use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

fn para(text: &str) -> Block {
    let mut p = Paragraph::new(text, Arc::default());
    p.props = ParaProps { line: Some(LineSpacing::Exact(300)), space_before: Some(0), space_after: Some(0), ..Default::default() };
    Block::para(p)
}

/// The x of the floating table's text from the cell's, and the height of the cell's row.
fn cell(x: i32, last: &str) -> (i32, i32) {
    let mut inner = Table::new(2, 1, 4300, Arc::default());
    inner.props.float = Some(TableFloat { x, y: 0, x_align: None, y_align: None, h_anchor: AnchorRel::Margin, v_anchor: AnchorRel::Paragraph, dist: [180, 180, 0, 0] });
    inner.props.borders = None;
    for row in &mut inner.rows {
        row.props.height = Some((400, HeightRule::Exact));
        row.cells[0].blocks = vec![para("in")];
    }
    let mut outer = Table::new(1, 1, 4508, Arc::default());
    outer.props.borders = None;
    outer.rows[0].cells[0].blocks = vec![para("cell"), Block::Table(Arc::new(inner)), para(last)];
    let mut doc = Document::default();
    Arc::make_mut(&mut doc.settings).compat_mode = 15;
    doc.body = vec![Block::Table(Arc::new(outer))];
    let layout = Engine::new().layout(&doc);
    let x = |text: &str| layout.pages[0].items.iter().find_map(|it| match it {
        Item::Para(p) if p.layout.shaped.text == *text => Some(p.x + p.layout.xs[0]),
        _ => None,
    });
    let t = &layout.tables[0];
    ((x("in").unwrap() - x("cell").unwrap()).round() as i32, (t.bottom - t.top).round() as i32)
}

#[test]
fn a_floating_table_stays_within_its_cell() {
    assert_eq!(cell(-108, ""), (0, 55));
    assert_eq!(cell(200, ""), (10, 55));
    assert_eq!(cell(0, "after"), (5, 70));
}

/// How far a floating table 100pt wide starts right of the edge of its 250pt wide cell, with margins of 20pt.
fn left(h_anchor: AnchorRel, x: i32, x_align: Option<PosAlign>) -> i32 {
    let mut inner = Table::new(1, 1, 2000, Arc::default());
    inner.props.float = Some(TableFloat { x, y: 0, x_align, y_align: None, h_anchor, v_anchor: AnchorRel::Paragraph, dist: [180, 180, 0, 0] });
    inner.rows[0].cells[0].blocks = vec![para("in")];
    let mut outer = Table::new(1, 1, 5000, Arc::default());
    outer.rows[0].cells[0].blocks = vec![para("cell"), Block::Table(Arc::new(inner)), para("")];
    let margin = |t: &mut Table| (t.props.cell_margins.left, t.props.cell_margins.right) = (Some(400), Some(400));
    margin(&mut outer);
    let doc = Document { body: vec![Block::Table(Arc::new(outer))], ..Default::default() };
    let layout = Engine::new().layout(&doc);
    let x = |text: &str| layout.pages[0].items.iter().find_map(|it| match it {
        Item::Para(p) if p.layout.shaped.text == *text => Some(p.x + p.layout.xs[0]),
        _ => None,
    });
    // (The inner table's own margin is 5.4pt.)
    (x("in").unwrap() - 5.4 - x("cell").unwrap() + 20.0).round() as i32
}

#[test]
fn a_floating_table_goes_by_the_text_or_the_edges_of_its_cell() {
    use AnchorRel::{Margin, Page};
    assert_eq!([left(Margin, 500, None), left(Page, 500, None)], [45, 25]);
    assert_eq!([left(Margin, 7000, None), left(Margin, -7000, None)], [150, 0]);
    assert_eq!([left(Margin, 0, Some(PosAlign::End)), left(Page, 0, Some(PosAlign::End))], [130, 150]);
    assert_eq!(left(Margin, 0, Some(PosAlign::Center)), 75);
}
