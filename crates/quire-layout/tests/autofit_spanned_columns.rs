//! Columns of an autofit table with cells across several: the cells' widths push the columns' ends to
//! the right as in a fixed table, and words of a cell that need more than its columns would take are
//! spread over them by what each needs and would take together. Measured in Word.

use std::sync::Arc;

use quire_layout::{Engine, Item};
use quire_model::*;

/// A cell `width` points wide (0: none) across `span` columns, with a picture `word` wide (0: none).
fn cell(blank: &Cell, (width, span, word): (i32, u16, i64)) -> Cell {
    let mut c = blank.clone();
    c.props.width = if width > 0 { TblWidth { w: width * 20, kind: WidthType::Dxa } } else { TblWidth { w: 0, kind: WidthType::Auto } };
    c.props.grid_span = span;
    let mut p = Paragraph::new("", Arc::default());
    if word > 0 {
        let image = Image { media: "x.png".into(), cx: word * 12_700, cy: 63_500, alt: None, crop: [0.0; 4], adjust: Default::default(), anchor: None, source_xml: None };
        p.insert_object(0, Inline::Image(image), &Arc::default());
    }
    c.blocks = vec![Block::para(p)];
    c
}

/// How wide the cells of the first row but its last are, in points.
fn columns(rows: &[&[(i32, u16, i64)]]) -> Vec<i32> {
    let mut t = Table::new(rows.len(), 1, 100, Arc::default());
    t.props.cell_margins = Margins { top: Some(0), left: Some(0), bottom: Some(0), right: Some(0) };
    for (row, cells) in t.rows.iter_mut().zip(rows) {
        let blank = row.cells[0].clone();
        row.cells = cells.iter().map(|&c| cell(&blank, c)).collect();
    }
    let doc = Document { body: vec![Block::Table(Arc::new(t)), Block::para(Paragraph::new("", Arc::default()))], ..Default::default() };
    let l = Engine::new().layout(&doc);
    let mut xs: Vec<f32> = l.pages[0].items.iter().filter_map(|i| if let Item::Para(p) = i { (p.path.len() == 4 && p.path[1] == 0).then_some(p.x) } else { None }).collect();
    xs.sort_by(f32::total_cmp);
    xs.windows(2).map(|w| (w[1] - w[0]).round() as i32).collect()
}

fn near(got: Vec<i32>, expected: &[i32]) {
    assert!(got.len() == expected.len() && got.iter().zip(expected).all(|(a, b)| (a - b).abs() <= 1), "{got:?}, not {expected:?}");
}

#[test]
fn cell_widths_push_the_columns_ends_to_the_right() {
    near(columns(&[&[(50, 1, 0), (100, 2, 0), (90, 1, 0)], &[(120, 2, 0), (80, 2, 0)]]), &[50, 100]);
    near(columns(&[&[(20, 1, 0), (60, 1, 0), (70, 1, 0)], &[(100, 2, 0), (30, 1, 0)]]), &[20, 80]);
}

#[test]
fn words_across_columns_spread_by_what_those_need_and_would_take() {
    near(columns(&[&[(20, 1, 0), (40, 1, 20), (10, 1, 0)], &[(60, 2, 190), (10, 1, 0)]]), &[49, 142]);
    near(columns(&[&[(20, 1, 20), (60, 1, 10), (10, 1, 0)], &[(80, 2, 190), (10, 1, 0)]]), &[69, 121]);
    // They have room where the columns are as wide as they'd like, whatever their own words need.
    near(columns(&[&[(20, 1, 50), (40, 1, 0), (10, 1, 0)], &[(60, 2, 80), (10, 1, 0)]]), &[50, 40]);
}
