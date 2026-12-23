//! Where a floating table with a row taller than the page stands, and how it goes on (measured in
//! Word).
use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

fn para(text: String) -> Block {
    let mut p = Paragraph::new(&text, Arc::new(CharProps { fonts: Fonts::all("Calibri"), size: Some(20), ..Default::default() }));
    (p.props.space_before, p.props.space_after, p.props.line) = (Some(0), Some(0), Some(LineSpacing::Exact(240)));
    Block::para(p)
}

/// Pages have 54 lines of 12pt; the table's only row has 70, and `before` lines come before it.
/// Returns the first line of the table on each page and its place, then the text's after it.
fn starts(compat: u8, before: usize, float: TableFloat) -> Vec<(usize, String, [i32; 2])> {
    let mut t = Table::new(1, 1, 3000, Default::default());
    t.props = TableProps { float: Some(float), fixed_layout: true, ..Default::default() };
    t.props.cell_margins = Margins { left: Some(0), right: Some(0), top: Some(0), bottom: Some(0) };
    t.rows[0].cells[0].blocks = (0..70).map(|i| para(format!("r{i}"))).collect();
    let mut body: Vec<Block> = (0..before).map(|_| para("b".into())).collect();
    body.push(Block::Table(Arc::new(t)));
    body.extend((0..20).map(|i| para(format!("t{i}"))));
    let mut doc = Document { body, ..Default::default() };
    Arc::make_mut(&mut doc.settings).compat_mode = compat;
    let l = Engine::new().layout(&doc);
    let mut out = Vec::new();
    for (n, page) in l.pages.iter().enumerate() {
        for kind in ["r", "t"] {
            let first = page.items.iter().find_map(|i| match i {
                Item::Para(p) if p.layout.shaped.text.starts_with(kind) => Some((n + 1, p.layout.shaped.text.to_string(), [p.x.round() as i32, p.line_top(p.lines.start as usize).round() as i32])),
                _ => None,
            });
            out.extend(first);
        }
    }
    out
}

fn at(v_anchor: AnchorRel, y: i32) -> TableFloat {
    TableFloat { v_anchor, h_anchor: AnchorRel::Margin, x: 2000, y, x_align: None, y_align: None, dist: [0; 4] }
}

fn s(page: usize, text: &str, place: [i32; 2]) -> (usize, String, [i32; 2]) {
    (page, text.into(), place)
}

#[test]
fn it_keeps_its_place_and_goes_on_at_the_top() {
    // 624pt are left below two lines: 52 lines.
    let page = |compat| starts(compat, 2, at(AnchorRel::Page, 2000));
    assert_eq!(page(14), [s(1, "r0", [172, 100]), s(2, "r52", [172, 72]), s(2, "t0", [72, 72])]);
    // From Word 2013 on it ends at the margin.
    assert_eq!(page(15), [s(1, "r0", [172, 100]), s(2, "r51", [172, 72]), s(2, "t0", [72, 72])]);
    assert_eq!(starts(15, 2, at(AnchorRel::Paragraph, 200)), [s(1, "r0", [172, 106]), s(2, "r51", [172, 72]), s(2, "t0", [72, 72])]);
}

#[test]
fn above_its_anchor_it_s_on_the_next_page_from_word_2013_on() {
    assert_eq!(starts(14, 20, at(AnchorRel::Page, 1800))[0], s(1, "r0", [172, 90]));
    assert_eq!(starts(15, 20, at(AnchorRel::Page, 1800))[0], s(2, "r0", [172, 90]));
    for compat in [14, 15] {
        assert_eq!(starts(compat, 20, at(AnchorRel::Paragraph, -300))[0], s(2, "r0", [172, 57]));
    }
}

#[test]
fn its_first_part_stays_on_the_paper() {
    // 408pt below the text: it can't start lower than 792 - 408.
    for compat in [14, 15] {
        assert_eq!(starts(compat, 20, at(AnchorRel::Page, 9000))[0], s(1, "r0", [172, 384]));
    }
}
