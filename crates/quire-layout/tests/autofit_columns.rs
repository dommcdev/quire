//! How Word shares an autofit table's width out among its columns (measured in Word): `w:tblGrid`
//! has no say, no column is narrower than its longest word, percentages are served before points,
//! and those before columns without a width.

use std::sync::Arc;

use quire_layout::Engine;
use quire_model::*;

const LONG: &str = "aa bb cc dd ee ff gg hh ii jj kk ll mm nn oo pp qq rr ss tt uu vv ww xx yy zz aa bb cc dd ee ff gg hh ii jj kk ll mm nn oo pp";
const WORD: &str = "Incomprehensibly";

fn auto() -> TblWidth {
    TblWidth { w: 0, kind: WidthType::Auto }
}

/// A width in points.
fn dxa(points: i32) -> TblWidth {
    TblWidth { w: points * 20, kind: WidthType::Dxa }
}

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

/// The width of a column that holds just `text`.
fn natural(text: &str) -> f32 {
    widths(table(auto(), &[&[(text, auto(), 1)]]))[0]
}

fn check(what: &str, width: TblWidth, rows: &[Cells], expected: &[f32]) {
    let got = widths(table(width, rows));
    assert!(got.len() == expected.len() && got.iter().zip(expected).all(|(a, b)| (a - b).abs() < 0.2), "{what}: {got:?}, not {expected:?}");
}

#[test]
fn the_grid_has_no_say() {
    let rows: [Cells; 1] = [&[(WORD, auto(), 1), ("aa bb", auto(), 1)]];
    let mut t = table(dxa(300), &rows);
    t.grid = vec![200, 9000];
    assert_eq!(widths(t), widths(table(dxa(300), &rows)));
}

#[test]
fn columns_share_the_table_width_by_their_own() {
    let (word, short) = (natural(WORD), natural("aa bb"));
    // Never narrower than their words, though the table asks for it.
    check("narrow table", dxa(20), &[&[(WORD, dxa(10), 1)]], &[word]);
    check("narrow percentage", pct(2), &[&[(WORD, auto(), 1)]], &[word]);
    check("own width", auto(), &[&[(WORD, dxa(10), 1), ("a", dxa(80), 1)]], &[word, 80.0]);
    // Without widths, by what they hold; with them, by those.
    let k = 300.0 / (word + short);
    check("wide table", dxa(300), &[&[(WORD, auto(), 1), ("aa bb", auto(), 1)]], &[word * k, short * k]);
    check("wide table, own widths", dxa(300), &[&[("a", dxa(40), 1), ("a", dxa(80), 1)]], &[100.0, 200.0]);
    // The widest cell of the column counts.
    check("rows differ", auto(), &[&[("a", dxa(50), 1), ("a", dxa(150), 1)], &[("a", dxa(100), 1), ("a", dxa(50), 1)]], &[100.0, 150.0]);
    // A column without a width takes what the others leave, and gives way first.
    check("the rest", dxa(300), &[&[("a", dxa(50), 1), ("a", auto(), 1)]], &[50.0, 250.0]);
    check("the rest of long text", dxa(300), &[&[(LONG, dxa(50), 1), (LONG, auto(), 1)]], &[50.0, 250.0]);
    check("percent first", dxa(300), &[&[("a", dxa(100), 1), ("a", pct(30), 1), (LONG, auto(), 1)]], &[100.0, 90.0, 110.0]);
    // Percentages make an auto-width table wide enough for its other columns.
    check("percent of auto", auto(), &[&[("a", dxa(100), 1), ("a", pct(50), 1)]], &[100.0, 100.0]);
}

#[test]
fn cells_across_columns_widen_them() {
    let (word, a) = (natural(WORD), natural("a"));
    let below: Cells = &[("a", auto(), 1), ("a", auto(), 1)];
    check("a word across", auto(), &[&[(WORD, auto(), 2)], below], &[word / 2.0, word / 2.0]);
    check("a width across", auto(), &[&[("a", dxa(200), 2)], below], &[100.0, 100.0]);
    check("the last column gets it", auto(), &[&[("a", dxa(250), 2)], &[("a", dxa(50), 1), ("a", dxa(75), 1)]], &[50.0, 200.0]);
    // No cell is just the middle column: it has what the others leave of the cells across it.
    let ragged: [Cells; 2] = [&[("a", dxa(150), 2), ("a", dxa(100), 1)], &[("a", dxa(100), 1), ("a", dxa(150), 2)]];
    check("ragged", auto(), &ragged, &[100.0, 50.0, 100.0]);
    assert!(a < 50.0);
}

#[test]
fn a_nested_table_widens_its_cell() {
    let outer = |inner: Table| {
        let mut t = table(dxa(300), &[&[("a", dxa(50), 1), (LONG, auto(), 1)]]);
        t.rows[0].cells[0].blocks.insert(0, Block::Table(Arc::new(inner)));
        widths(t)[0]
    };
    let pad = 10.0 + 0.5;
    // To its words, or to its own width.
    let word = outer(table(auto(), &[&[(WORD, dxa(150), 1)]]));
    assert!((word - natural(WORD) - pad).abs() < 0.3, "{word}");
    let own = outer(table(dxa(150), &[&[("a", auto(), 1)]]));
    assert!((own - 150.0 - pad).abs() < 0.3, "{own}");
}

#[test]
fn own_widths_win_over_the_grid_in_fixed_tables() {
    let mut t = table(auto(), &[&[(WORD, dxa(20), 1), ("a", dxa(100), 1)]]);
    t.props.fixed_layout = true;
    assert_eq!(widths(t), [20.0, 100.0]);
}
