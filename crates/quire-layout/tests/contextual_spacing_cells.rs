//! Contextual spacing goes by the paragraphs before and after in the document, whatever cell or
//! table they're in, and the mark ending each table row counts as one of the default style
//! (measured in Word with 10pt before and 18pt after, here with lines of exactly 12pt).

use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

/// "Normal" and "Other", both with contextual spacing.
fn sheet() -> StyleSheet {
    let para = ParaProps { space_before: Some(200), space_after: Some(360), line: Some(LineSpacing::Exact(240)), contextual_spacing: Some(true), ..Default::default() };
    let style = |id: &str, is_default| Style {
        id: id.into(),
        name: id.into(),
        kind: StyleKind::Paragraph,
        based_on: None,
        next: None,
        link: None,
        para: para.clone(),
        chars: CharProps::default(),
        table: None,
        table_cond: Vec::new(),
        is_default,
        hidden: false,
        ui_priority: None,
        q_format: true,
        source_xml: None,
        dirty: false,
    };
    StyleSheet::new(CharProps::default(), ParaProps::default(), vec![style("Normal", true), style("Other", false)])
}

fn para(style: &str) -> Block {
    let mut p = Paragraph::new("x", Arc::default());
    p.props.style = Some(style.into());
    Block::para(p)
}

/// The tops of the paragraphs in document order, from the first one's space before, for a table
/// of these rows of cells and a "Normal" paragraph after it.
fn tops(rows: &[&[&str]]) -> Vec<f32> {
    let mut t = Table::new(rows.len(), rows[0].len(), 4000, Arc::default());
    t.props.borders = None;
    for (row, styles) in t.rows.iter_mut().zip(rows) {
        for (cell, style) in row.cells.iter_mut().zip(*styles) {
            cell.blocks = vec![para(style)];
        }
    }
    let mut d = Document::default();
    d.styles = Arc::new(sheet());
    d.body = vec![Block::Table(Arc::new(t)), para("Normal")];
    let l = Engine::new().layout(&d);
    l.pages[0].items.iter().filter_map(|i| if let Item::Para(p) = i { Some(p.oy - 72.0) } else { None }).collect()
}

#[test]
fn contextual_spacing_crosses_cells_and_rows() {
    let check = |rows: &[&[&str]], want: &[f32]| {
        let got = tops(rows);
        assert!(got.len() == want.len() && got.iter().zip(want).all(|(a, b)| (a - b).abs() < 0.1), "{rows:?}: {got:?}, Word {want:?}");
    };
    // One style: only the first paragraph keeps its space before, the one beside it doesn't.
    check(&[&["Normal"], &["Normal"], &["Normal"]], &[10.0, 22.0, 34.0, 46.0]);
    check(&[&["Normal", "Normal"], &["Normal", "Normal"]], &[10.0, 0.0, 22.0, 22.0, 34.0]);
    // Another style keeps its spacing next to the default one's, row marks included.
    check(&[&["Normal"], &["Other"], &["Normal"]], &[10.0, 32.0, 62.0, 74.0]);
    check(&[&["Other"], &["Other"]], &[10.0, 50.0, 80.0]);
    check(&[&["Other", "Other"], &["Other", "Other"]], &[10.0, 0.0, 40.0, 30.0, 60.0]);
}
