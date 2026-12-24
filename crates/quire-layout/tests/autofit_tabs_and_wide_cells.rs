//! What an autofit table's columns are wide for: spaces at a line's end don't count, tabs go to
//! their stops, and a wide cell across columns makes all of them wider alike (measured in Word).

use std::sync::Arc;

use quire_layout::Engine;
use quire_model::*;

/// The widths of the columns of an autofit table with rows of cells: a paragraph, the cell's width
/// in points (0: none) and the columns it's across.
fn widths(mode: u8, rows: Vec<Vec<(Paragraph, i32, u16)>>) -> Vec<f32> {
    let columns = rows[0].iter().map(|c| c.2 as usize).sum();
    let mut t = Table::new(rows.len(), columns, 3000, Arc::default());
    t.props.width = TblWidth { w: 0, kind: WidthType::Auto };
    t.props.cell_margins = Margins { top: Some(0), left: Some(0), bottom: Some(0), right: Some(0) };
    t.props.borders = None;
    for (row, cells) in t.rows.iter_mut().zip(rows) {
        row.cells.truncate(cells.len());
        for (cell, (p, w, span)) in row.cells.iter_mut().zip(cells) {
            cell.blocks = vec![Block::para(p)];
            cell.props.width = if w > 0 { TblWidth { w: w * 20, kind: WidthType::Dxa } } else { TblWidth { w: 0, kind: WidthType::Auto } };
            cell.props.grid_span = span;
        }
    }
    let mut doc = Document::default();
    Arc::make_mut(&mut doc.settings).compat_mode = mode;
    doc.body = vec![Block::Table(Arc::new(t))];
    let edges = Engine::new().layout(&doc).tables[0].edges.clone();
    edges.windows(2).map(|e| e[1] - e[0]).collect()
}

fn para(text: &str) -> Paragraph {
    Paragraph::new(text, Arc::default())
}

/// How wide a column without a width is for `p`, and one of a point.
fn natural(mode: u8, p: &Paragraph) -> (f32, f32) {
    let of = |w| widths(mode, vec![vec![(p.clone(), w, 1), (para("q"), 0, 1)]])[0];
    (of(0), of(1))
}

fn close(got: f32, expected: f32) {
    assert!((got - expected).abs() < 0.3, "{got}, not {expected}");
}

#[test]
fn spaces_at_the_end_of_a_line_do_not_count() {
    let plain = natural(15, &para("one two")).0;
    close(natural(15, &para("one two   ")).0, plain);
    close(natural(15, &para("one two  \none")).0, plain);
    assert!(natural(15, &para(" one two")).0 > plain + 1.0);
}

#[test]
fn tabs_go_to_their_stops() {
    let (one, two) = (natural(15, &para("one")).0, natural(15, &para("two")).0);
    close(natural(15, &para("one\ttwo")).0, 36.0 + two);
    close(natural(15, &para("one\t")).0, 36.0);
    // The word after a tab stays with it.
    close(natural(15, &para("one\ttwo")).1, 36.0 - one + two);
    let stop = |align| {
        let mut p = para("one\ttwo");
        p.props.tabs = Some(vec![TabStop { pos: 3000, align, leader: TabLeader::None }].into());
        natural(15, &p)
    };
    close(stop(TabAlign::Left).0, 150.0 + two);
    close(stop(TabAlign::Right).0, 150.0);
    close(stop(TabAlign::Center).0, 150.0 + two / 2.0);
    close(stop(TabAlign::Right).1, 150.0 - one);
}

#[test]
fn before_word_2013_tabs_are_measured_as_if_there_were_no_indent() {
    let two = natural(15, &para("two")).0;
    let mut p = para("one\ttwo");
    p.props.indent_left = Some(400);
    close(natural(15, &p).0, 72.0 + two);
    close(natural(14, &p).0, 20.0 + 36.0 + two);
}

#[test]
fn a_wide_cell_across_columns_makes_all_wider_alike() {
    let texts = |ws: [i32; 3]| {
        let cells = ["one two", "one two three", "x"].iter().zip(ws).map(|(t, w)| (para(t), w, 1)).collect::<Vec<_>>();
        widths(15, vec![cells, vec![(para("s"), 400, 3)]])
    };
    let own = [natural(15, &para("one two")).0, 100.0, natural(15, &para("x")).0];
    let by = 400.0 / own.iter().sum::<f32>();
    let got = texts([0, 100, 0]);
    (0..3).for_each(|i| close(got[i], own[i] * by));
    // The last gets the rest where the others have widths.
    let got = texts([80, 100, 0]);
    [80.0, 100.0, 220.0].iter().zip(got).for_each(|(w, g)| close(g, *w));
}
