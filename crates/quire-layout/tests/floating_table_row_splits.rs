//! Rows of a floating table that doesn't fit the page split across pages like those of others
//! (measured in Word).
use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

fn para(text: String) -> Block {
    let mut p = Paragraph::new(&text, Arc::new(CharProps { fonts: Fonts::all("Calibri"), size: Some(20), ..Default::default() }));
    (p.props.space_before, p.props.space_after, p.props.line) = (Some(0), Some(0), Some(LineSpacing::Exact(240)));
    Block::para(p)
}

/// Pages have 54 lines of 12pt. After `before` lines comes a table with a row `high` points high, one
/// of four lines and one of a single line. Returns the pages of its lines and of the text after it.
fn pages(compat: u8, before: usize, high: i32, (v_anchor, y): (AnchorRel, i32), change: impl Fn(&mut RowProps)) -> [Vec<usize>; 4] {
    let mut t = Table::new(3, 1, 3000, Default::default());
    let float = TableFloat { v_anchor, h_anchor: AnchorRel::Margin, x: 2000, y, x_align: None, y_align: None, dist: [0; 4] };
    t.props = TableProps { float: Some(float), fixed_layout: true, ..Default::default() };
    t.props.cell_margins = Margins { left: Some(0), right: Some(0), top: Some(0), bottom: Some(0) };
    t.rows[0].props.height = Some((high * 20, HeightRule::Exact));
    change(&mut t.rows[1].props);
    for (row, (name, lines)) in t.rows.iter_mut().zip([("a", 1), ("b", 4), ("c", 1)]) {
        row.cells[0].blocks = vec![para(vec![name; lines].join("\n"))];
    }
    let mut body: Vec<Block> = (0..before).map(|_| para("before".into())).collect();
    body.push(Block::Table(Arc::new(t)));
    body.push(para("text".into()));
    let mut doc = Document { body, ..Default::default() };
    Arc::make_mut(&mut doc.settings).compat_mode = compat;
    let l = Engine::new().layout(&doc);
    ["a", "b", "c", "text"].map(|name| {
        let lines = l.pages.iter().enumerate().flat_map(|(n, page)| page.items.iter().map(move |i| (n + 1, i)));
        lines
            .filter_map(|(n, i)| match i {
                Item::Para(p) if p.layout.shaped.text.split('\n').next() == Some(name) => Some(vec![n; p.lines.len()]),
                _ => None,
            })
            .flatten()
            .collect()
    })
}

const TEXT: (AnchorRel, i32) = (AnchorRel::Paragraph, 0);
const TOP: (AnchorRel, i32) = (AnchorRel::Page, 1440);

#[test]
fn a_row_splits_where_the_page_ends() {
    for compat in [14, 15] {
        for place in [TEXT, TOP, (AnchorRel::Margin, 0)] {
            assert_eq!(pages(compat, 0, 618, place, |_| ()), [vec![1], vec![1, 1, 2, 2], vec![2], vec![2]], "{compat} {place:?}");
        }
        // Its least height has to fit.
        assert_eq!(pages(compat, 0, 618, TEXT, |r| r.height = Some((800, HeightRule::AtLeast)))[1], [2; 4]);
    }
    // A line alone only goes on before Word 2013.
    assert_eq!(pages(14, 0, 630, TEXT, |_| ())[1], [1, 2, 2, 2]);
    assert_eq!(pages(15, 0, 630, TEXT, |_| ())[1], [2; 4]);
}

#[test]
fn from_word_2013_on_rows_split_even_if_they_cant() {
    assert_eq!(pages(14, 0, 618, TEXT, |r| r.cant_split = true)[1], [2; 4]);
    assert_eq!(pages(15, 0, 618, TEXT, |r| r.cant_split = true)[1], [1, 1, 2, 2]);
}

#[test]
fn one_placed_by_the_page_has_the_room_below_the_text() {
    // 588pt below five lines.
    assert_eq!(pages(14, 5, 552, TOP, |_| ()), [vec![1], vec![1, 1, 1, 2], vec![2], vec![2]]);
    // Above the text it moves on whole.
    assert_eq!(pages(15, 5, 552, TOP, |_| ()), [vec![2], vec![2; 4], vec![2], vec![2]]);
    // Low on the page it runs over the margin before Word 2013, and splits from then on.
    let low = (AnchorRel::Page, 7680);
    assert_eq!(pages(14, 5, 300, low, |_| ()), [vec![1], vec![1; 4], vec![1], vec![1]]);
    assert_eq!(pages(15, 5, 300, low, |_| ()), [vec![1], vec![1, 1, 2, 2], vec![2], vec![2]]);
}
