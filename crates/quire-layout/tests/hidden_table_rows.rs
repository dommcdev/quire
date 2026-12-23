//! A table row with `w:hidden` whose text is hidden down to every mark isn't there, whatever its
//! height, and a table of only such rows takes no room. With either alone the row stays. Measured in
//! Word (modes none and 15).

use std::sync::Arc;

use quire_layout::{Engine, Item};
use quire_model::*;

fn paragraph(text: &str, hidden: bool, mark: bool) -> Block {
    let vanish = |on: bool| Arc::new(CharProps { hidden: on.then_some(true), ..Default::default() });
    let mut p = Paragraph::new(text, vanish(hidden));
    p.mark = vanish(mark);
    Block::para(p)
}

/// The tops of the paragraphs that show in a table of these rows and after it, with their paths.
fn tops(rows: Vec<(bool, Vec<Block>)>) -> Vec<(Vec<u32>, i32)> {
    let mut t = Table::new(rows.len(), 1, 4000, Arc::default());
    for (row, (hidden, blocks)) in t.rows.iter_mut().zip(rows) {
        row.props.extra = hidden.then(|| "<w:hidden/>".into());
        row.props.height = Some((400, HeightRule::Exact));
        row.cells[0].blocks = blocks;
    }
    let doc = Document { body: vec![Block::Table(Arc::new(t)), paragraph("end", false, false)], ..Default::default() };
    let l = Engine::new().layout(&doc);
    let top = l.pages[0].body.0;
    l.pages[0].items.iter().filter_map(|i| if let Item::Para(p) = i { Some((p.path.to_vec(), (p.oy - top).round() as i32)) } else { None }).collect()
}

#[test]
fn hidden_rows_with_hidden_text_are_left_out() {
    let (shown, hidden) = (|| vec![paragraph("a", false, false)], || vec![paragraph("h", true, true)]);
    let end = |rows| tops(rows).last().unwrap().1;
    assert_eq!(end(vec![(true, hidden())]), 0);
    assert_eq!(end(vec![(true, hidden()), (true, hidden())]), 0);
    let one = end(vec![(false, shown())]);
    assert!(one >= 20);
    for rows in [vec![(false, hidden())], vec![(true, shown())], vec![(true, vec![paragraph("h", true, false)])], vec![(true, vec![paragraph("h", false, true)])]] {
        assert_eq!(end(rows), one);
    }
    // The others close up, and keep their numbers.
    let all = tops(vec![(false, shown()), (true, hidden()), (false, shown())]);
    let two = tops(vec![(false, shown()), (false, shown())]);
    assert_eq!(all.iter().map(|p| p.1).collect::<Vec<_>>(), two.iter().map(|p| p.1).collect::<Vec<_>>());
    assert_eq!(all[1].0, [0, 2, 0, 0]);
}
