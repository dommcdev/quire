//! A row's exceptions to its table's borders (`w:tblPrEx/w:tblBorders`), measured in Word.
use std::sync::Arc;

use quire_layout::{Engine, Item};
use quire_model::*;

fn line(size: u16) -> Option<Border> {
    Some(Border { style: BorderStyle::Single, size, space: 0, color: Color::Auto })
}

fn all(size: u16) -> Borders {
    Borders { top: line(size), left: line(size), bottom: line(size), right: line(size), between: line(size), inside_v: line(size), ..Default::default() }
}

/// The thickness of each row's top, left and inner line and of the table's bottom, from a table of
/// these borders whose rows have these exceptions.
fn lines(table: Borders, rows: &[Option<Borders>]) -> (Vec<[f32; 3]>, f32) {
    let cell = || Cell { props: CellProps { grid_span: 1, ..Default::default() }, blocks: vec![Block::para(Paragraph::default())] };
    let rows = rows.iter().map(|b| Row { props: RowProps { borders: *b, ..Default::default() }, cells: vec![cell(), cell()] }).collect();
    let t = Table { props: TableProps { borders: Some(table), fixed_layout: true, ..Default::default() }, grid: vec![1500, 1500], rows, rev: next_rev() };
    let doc = Document { body: vec![Block::Table(Arc::new(t)), Block::para(Paragraph::default())], ..Default::default() };
    let out = Engine::new().layout(&doc);
    let (mut across, mut down) = (Vec::new(), Vec::new());
    for i in &out.pages[0].items {
        if let Item::Line { x, y, w, h, .. } = i {
            if w > h { across.push((*y, *x, *h)) } else { down.push((*y, *x, *w)) }
        }
    }
    across.sort_by(|a, b| a.partial_cmp(b).unwrap());
    down.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let bottom = across.last().unwrap().2;
    // (Two cells' tops, and three lines down, per row.)
    let rows = across.chunks(2).zip(down.chunks(3)).map(|(a, d)| [a[0].2, d[0].2, d[1].2]).collect();
    (rows, bottom)
}

#[test]
fn a_rows_borders_replace_the_tables() {
    // The stronger of two rows' inside lines is drawn between them.
    let (rows, bottom) = lines(all(8), &[None, Some(all(12)), None, None]);
    assert_eq!(rows, [[1.0, 1.0, 1.0], [1.5, 1.5, 1.5], [1.5, 1.0, 1.0], [1.0, 1.0, 1.0]]);
    assert_eq!(bottom, 1.0);
}

#[test]
fn only_the_outer_rows_have_a_top_or_a_bottom() {
    let ends = Some(Borders { top: line(12), bottom: line(12), ..Default::default() });
    assert_eq!(lines(all(8), &[None, ends, None]), (vec![[1.0; 3]; 3], 1.0));
    assert_eq!(lines(all(8), &[ends, None, ends]), (vec![[1.5, 1.0, 1.0], [1.0; 3], [1.0; 3]], 1.5));
}
