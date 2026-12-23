//! Which parts of a table style a cell gets, and where their borders go (measured in Word).

use std::sync::Arc;

use quire_layout::{Engine, Item};
use quire_model::*;

const N: usize = 4;

fn part(kind: CondKind, shade: u32) -> TableCond {
    TableCond { kind: Some(kind), shading: Some(Some(Rgb(shade))), ..Default::default() }
}

fn framed(kind: CondKind) -> TableCond {
    let line = |c| Some(Border::single(24, Rgb(c)));
    let borders = Borders { top: line(1), left: line(2), bottom: line(3), right: line(4), between: line(5), inside_v: line(6), ..Default::default() };
    TableCond { kind: Some(kind), borders, ..Default::default() }
}

/// A table of four by four cells of 50pt, its first `heads` rows headings, in a style with `parts`.
fn table(parts: Vec<TableCond>, look: &str, heads: usize) -> Vec<Item> {
    let mut style = Style::para("S", "S");
    style.kind = StyleKind::Table;
    style.table = Some(TableProps::default());
    style.table_cond = parts;
    let mut t = Table::new(N, N, 4000, Default::default());
    t.props = TableProps { style: Some("S".into()), look: Some(format!("<w:tblLook {look}/>").into()), fixed_layout: true, ..Default::default() };
    for (i, r) in t.rows.iter_mut().enumerate() {
        r.props.header = i < heads;
        r.props.height = Some((400, HeightRule::Exact));
    }
    let mut doc = Document { body: vec![Block::Table(Arc::new(t)), Block::para(Paragraph::default())], ..Default::default() };
    let mut styles = doc.styles.styles.clone();
    styles.push(style);
    doc.styles = Arc::new(StyleSheet::new(doc.styles.default_chars.clone(), doc.styles.default_para.clone(), styles));
    Engine::new().layout(&doc).pages[0].items.clone()
}

/// The cells' shading, a row a string: a digit each, or a dot.
fn shades(parts: Vec<TableCond>, look: &str, heads: usize) -> Vec<String> {
    let mut out = vec![vec!['.'; N]; N];
    let items = table(parts, look, heads);
    let rects: Vec<_> = items.iter().filter_map(|it| if let Item::Rect { x, y, w, h, color } = it { Some((*x + w / 2.0, *y + h / 2.0, color.0)) } else { None }).collect();
    for (x, y, c) in rects {
        out[((y - 72.0) / 20.0) as usize][((x - 72.0) / 50.0) as usize] = char::from_digit(c, 10).unwrap();
    }
    out.into_iter().map(|r| r.into_iter().collect()).collect()
}

/// How long the lines of each colour are across and down, in cells.
fn lines(kind: CondKind, look: &str, heads: usize) -> [[i32; 2]; 6] {
    // By the cells they run along, as the two sharing an edge may both draw it.
    let mut out: [[std::collections::BTreeSet<(i32, i32)>; 2]; 6] = Default::default();
    for it in table(vec![framed(kind)], look, heads) {
        if let Item::Line { x, y, w, h, color, .. } = it {
            let (across, col, row) = (w > h, (x - 72.0) / 50.0, (y - 72.0) / 20.0);
            let n = if across { w / 50.0 } else { h / 20.0 }.round() as i32;
            let (col, row) = (col.round() as i32, row.round() as i32);
            out[color.0 as usize - 1][!across as usize].extend((0..n).map(|i| if across { (col + i, row) } else { (col, row + i) }));
        }
    }
    out.map(|c| c.map(|v| v.len() as i32))
}

const BANDS: [(CondKind, u32); 4] = [(CondKind::Band1Horz, 1), (CondKind::Band2Horz, 2), (CondKind::Band1Vert, 3), (CondKind::Band2Vert, 4)];

fn bands(n: std::ops::Range<usize>) -> Vec<TableCond> {
    BANDS[n].iter().map(|&(k, c)| part(k, c)).collect()
}

#[test]
fn column_bands_win_over_row_bands() {
    assert_eq!(shades(bands(0..4), r#"w:val="0000""#, 0), ["3434"; 4]);
    assert_eq!(shades(bands(0..3), r#"w:val="0000""#, 0), ["3131", "3232", "3131", "3232"]);
}

#[test]
fn bands_start_after_a_first_row_or_column_the_style_has() {
    let all = r#"w:val="01E0""#;
    assert_eq!(shades(bands(0..2), all, 0), ["1111", "2222", "1111", "2222"]);
    let mut parts = bands(0..2);
    parts.push(part(CondKind::FirstRow, 5));
    assert_eq!(shades(parts, all, 0), ["5555", "1111", "2222", "1111"]);
    // A corner makes both its row and its column.
    let mut parts = bands(0..4);
    parts.push(part(CondKind::NwCell, 5));
    assert_eq!(shades(parts, all, 0), ["5343", "1343", "2343", "1343"]);
}

#[test]
fn heading_rows_count_as_the_first_row() {
    let mut parts = bands(0..2);
    parts.push(part(CondKind::FirstRow, 5));
    assert_eq!(shades(parts, r#"w:val="0420""#, 2), ["5555", "5555", "1111", "2222"]);
}

#[test]
fn named_looks_leave_out_the_number() {
    let parts = || [bands(0..2), vec![part(CondKind::FirstCol, 5), part(CondKind::LastCol, 6)]].concat();
    assert_eq!(shades(parts(), r#"w:val="0400""#, 0), ["1111", "2222", "1111", "2222"]);
    assert_eq!(shades(parts(), r#"w:val="0400" w:firstRow="0""#, 0), ["5..6"; 4]);
}

#[test]
fn borders_go_around_a_part_and_between_its_cells() {
    // Colours: top, left, bottom, right, between rows, between columns; across and down.
    assert_eq!(lines(CondKind::FirstCol, r#"w:val="0680""#, 0), [[1, 0], [0, 4], [1, 0], [0, 4], [3, 0], [0, 0]]);
    assert_eq!(lines(CondKind::FirstRow, r#"w:val="0620""#, 0), [[4, 0], [0, 1], [4, 0], [0, 1], [0, 0], [0, 3]]);
    assert_eq!(lines(CondKind::FirstRow, r#"w:val="0620""#, 2), [[4, 0], [0, 2], [4, 0], [0, 2], [4, 0], [0, 6]]);
    // Not around all the rows together if they are all headings.
    assert_eq!(lines(CondKind::FirstRow, r#"w:val="0620""#, 4)[2], [16, 0]);
}
