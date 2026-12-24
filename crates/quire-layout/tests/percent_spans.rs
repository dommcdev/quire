//! Autofit tables whose widths in percent say where every column ends, with cells across several of
//! them: those alone size the columns, and a long word across some spreads by them (measured in Word).
use std::sync::Arc;

use quire_layout::Engine;
use quire_model::*;

fn pct(percent: i32) -> TblWidth {
    TblWidth { w: percent * 50, kind: WidthType::Pct }
}
/// A row of cells: text, own width, columns spanned.
type Cells<'a> = &'a [(&'a str, TblWidth, u16)];

fn table(width: TblWidth, rows: &[Cells]) -> Table {
    let columns = rows[0].iter().map(|c| c.2 as usize).sum();
    let mut t = Table::new(rows.len(), columns, 3000, Arc::default());
    t.props.width = width;
    for (row, cells) in t.rows.iter_mut().zip(rows) {
        row.cells.truncate(cells.len());
        for (cell, (text, width, span)) in row.cells.iter_mut().zip(*cells) {
            cell.blocks = vec![Block::para(Paragraph::new(text, Arc::default()))];
            (cell.props.width, cell.props.grid_span) = (*width, *span);
        }
    }
    t
}
fn widths(t: Table) -> Vec<f32> {
    let mut doc = Document::default();
    doc.body = vec![Block::Table(Arc::new(t))];
    let edges = Engine::new().layout(&doc).tables[0].edges.clone();
    edges.windows(2).map(|e| e[1] - e[0]).collect()
}

/// Checks where the columns end, as shares of a table as wide as the page.
#[track_caller]
fn check(rows: &[Cells], ends: &[f32]) {
    let w = widths(table(pct(100), rows));
    let sum: f32 = w.iter().sum();
    let got: Vec<f32> = w.iter().scan(0.0, |x, w| { *x += w; Some(*x / sum) }).collect();
    assert!(got.len() == ends.len() && got.iter().zip(ends).all(|(a, b)| (a - b).abs() < 0.001), "{got:?}, not {ends:?}");
}

#[test]
fn cells_across_columns_say_where_they_end() {
    check(&[&[("c", pct(20), 1), ("f", pct(10), 1), ("g", pct(70), 1)], &[("a", pct(30), 2), ("b", pct(70), 1)], &[("c", pct(10), 1), ("d", pct(90), 2)]], &[0.2, 0.3, 1.0]);
    // The second and third column have no cell of their own.
    check(&[&[("a", pct(10), 1), ("b", pct(50), 2), ("c", pct(40), 1)], &[("d", pct(30), 2), ("e", pct(70), 2)]], &[0.1, 0.3, 0.6, 1.0]);
}

#[test]
fn a_word_that_fits_across_columns_moves_none() {
    check(&[&[("c", pct(10), 1), ("d", pct(30), 1), ("e", pct(60), 1)], &[("Unbreakablewordthatisquitelong", pct(40), 2), ("b", pct(60), 1)]], &[0.1, 0.4, 1.0]);
}
