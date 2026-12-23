//! The columns of a fixed table end as far right as a cell ending there puts them, going by where the
//! cell starts and its own width, whatever the grid says and in whichever row it is. Columns a row
//! leaves out count like a cell, and the grid for cells without a width. A table width stretches them
//! all. Measured in Word (modes none and 15).

use std::sync::Arc;

use quire_layout::{Engine, Item};
use quire_model::*;

/// The widths in points of a table's columns, as the text in its last row shows them, for rows of
/// cells with a width (0: none) and a span.
fn columns(grid: &[i32], width: i32, rows: &[&[(i32, u16)]]) -> Vec<i32> {
    let mut t = Table::new(rows.len(), 1, 100, Arc::default());
    t.props.fixed_layout = true;
    if width > 0 {
        t.props.width = TblWidth { w: width * 20, kind: WidthType::Dxa };
    }
    t.grid = grid.iter().map(|g| g * 20).collect();
    for (row, cells) in t.rows.iter_mut().zip(rows) {
        let blank = row.cells[0].clone();
        row.cells = cells
            .iter()
            .map(|&(w, span)| {
                let mut c = blank.clone();
                c.props.width = if w > 0 { TblWidth { w: w * 20, kind: WidthType::Dxa } } else { TblWidth { w: 0, kind: WidthType::Auto } };
                c.props.grid_span = span;
                c.blocks = vec![Block::para(Paragraph::new("x", Arc::default()))];
                c
            })
            .collect();
    }
    let doc = Document { body: vec![Block::Table(Arc::new(t)), Block::para(Paragraph::new("", Arc::default()))], ..Default::default() };
    let l = Engine::new().layout(&doc);
    let last = rows.len() as u32 - 1;
    let mut xs: Vec<f32> = l.pages[0].items.iter().filter_map(|i| if let Item::Para(p) = i { (p.path.len() == 4 && p.path[1] == last).then_some(p.x) } else { None }).collect();
    xs.sort_by(f32::total_cmp);
    xs.windows(2).map(|w| (w[1] - w[0]).round() as i32).collect()
}

#[test]
fn columns_go_by_the_cells_that_end_at_them() {
    // The grid is short of columns, and the first row's second cell covers what it leaves out.
    assert_eq!(columns(&[50, 200], 0, &[&[(50, 1), (200, 4)], &[(50, 1), (90, 1), (40, 1), (30, 1), (40, 1)]]), [50, 90, 40, 30]);
    // The wider of two cells in a column counts, in any row, and pushes what's after it.
    for grid in [&[50][..], &[50, 60, 70]] {
        assert_eq!(columns(grid, 0, &[&[(80, 1), (50, 1), (50, 1)], &[(50, 1), (50, 1), (50, 1)]]), [80, 50]);
        assert_eq!(columns(grid, 0, &[&[(120, 2), (50, 1)], &[(50, 1), (150, 2)]]), [50]);
        assert_eq!(columns(grid, 0, &[&[(50, 1), (150, 2)], &[(120, 2), (50, 1)]]), [120]);
    }
    // Those without a width go by the grid.
    assert_eq!(columns(&[50, 60, 70], 0, &[&[(50, 1), (100, 1), (30, 1)], &[(0, 1), (0, 1), (0, 1)]]), [50, 100]);
    assert_eq!(columns(&[50], 0, &[&[(50, 1), (0, 1), (70, 1)]]), [50, 18]);
    // All are stretched to the table's width.
    assert_eq!(columns(&[50], 260, &[&[(50, 1), (100, 2)], &[(50, 1), (90, 1), (60, 1)]]), [65, 117]);
}
