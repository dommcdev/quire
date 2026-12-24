//! Cells that don't wrap (`w:noWrap`) and rows that can't split (`w:cantSplit`). Measured in Word.
use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

fn layout(t: Table, mode: u32) -> DocLayout {
    let mut d = Document::default();
    d.body = vec![Block::Table(Arc::new(t)), Block::para(Paragraph::new("", Arc::default()))];
    Arc::make_mut(&mut d.settings).compat_mode = mode as _;
    Engine::new().layout(&d)
}

#[test]
fn a_cell_that_does_not_wrap_keeps_its_width() {
    let widths = |tag: &str| {
        let mut t = Table::new(1, 3, 3000, Arc::default());
        t.props.width = TblWidth { w: 0, kind: WidthType::Auto };
        for (cell, w) in t.rows[0].cells.iter_mut().zip([4000, 4000, 8000]) {
            cell.blocks = vec![Block::para(Paragraph::new("some short words", Arc::default()))];
            cell.props.width = TblWidth { w, kind: WidthType::Dxa };
        }
        t.rows[0].cells[0].props.extra = Some(tag.into());
        let e = &layout(t, 15).tables[0].edges;
        e[1] - e[0]
    };
    assert!((widths("<w:noWrap/>") - 200.0).abs() < 0.5, "{}", widths("<w:noWrap/>"));
    for tag in ["", "<w:noWrap w:val=\"0\"/>"] {
        assert!(widths(tag) < 170.0, "{tag}: {}", widths(tag));
    }
}

#[test]
fn before_word_2013_the_header_stays_over_a_row_that_cannot_split() {
    // Lines of 20pt, 32 to a page: a header of 2, a row of 5 and one of `n`, then an empty
    // paragraph (on a new page after a part without the header).
    let second_page = |mode: u32, n: usize| {
        let mut t = Table::new(3, 1, 4000, Arc::default());
        for (row, lines) in t.rows.iter_mut().zip([2, 5, n]) {
            let mut p = Paragraph::new("x", Arc::default());
            p.props = ParaProps { line: Some(LineSpacing::Exact(400)), space_after: Some(0), ..Default::default() };
            row.cells[0].blocks = vec![Block::para(p); lines];
        }
        t.rows[0].props.header = true;
        t.rows[2].props.cant_split = true;
        let l = layout(t, mode);
        l.pages[1].items.iter().filter(|i| matches!(i, Item::Para(_))).count()
    };
    assert_eq!([second_page(12, 29), second_page(15, 29)], [32, 32]);
    assert_eq!([second_page(12, 31), second_page(15, 31)], [33, 31]);
}
