//! With cell spacing, vertically merged rows are tall enough for the first cell's text, its bottom border
//! and the spacing below it. Measured in Word (modes 11, 14 and 15).
use std::sync::Arc;

use quire_layout::{Engine, Item};
use quire_model::*;

/// From the last line of a merged cell to the text after it, below the table or in its next row.
fn below(spacing: i32, row_after: bool, bordered: bool) -> f32 {
    let mut d = Document::default();
    let st = Arc::make_mut(&mut d.styles);
    st.default_chars = CharProps { fonts: Fonts::all("Carlito"), size: Some(20), ..Default::default() };
    st.default_para = ParaProps { space_before: Some(0), space_after: Some(0), line: Some(LineSpacing::Multiple(1.0)), ..Default::default() };
    let para = |text: &str| Block::para(Paragraph::new(text, Arc::default()));
    let mut t = Table::new(2 + row_after as usize, 2, 2000, Arc::default());
    let b = bordered.then_some(Border { style: BorderStyle::Single, size: 24, space: 0, color: Color::Auto });
    t.props.borders = Some(Borders { top: b, left: b, bottom: b, right: b, between: b, inside_v: b, ..Default::default() });
    t.props.cell_spacing = Some(spacing);
    t.rows[0].cells[1].blocks = ["m", "m", "m", "m", "last"].map(para).into();
    t.rows[0].cells[1].props.v_merge = VMerge::Restart;
    t.rows[1].cells[1].props.v_merge = VMerge::Continue;
    if row_after {
        t.rows[2].cells[0].blocks = vec![para("after")];
    }
    d.body = vec![Block::Table(Arc::new(t)), para(if row_after { "" } else { "after" })];
    d.styles_changed();
    let l = Engine::new().layout(&d);
    let find = |text: &str| l.pages[0].items.iter().find_map(|i| if let Item::Para(p) = i { (p.layout.shaped.text == text).then(|| (p.line_top(0), p.layout.height)) } else { None }).unwrap();
    let (last, after) = (find("last"), find("after"));
    after.0 - last.0 - last.1
}

#[test]
fn merged_cells_leave_the_spacing_below_them() {
    // Beyond the line itself: twice the spacing, and 3 point borders of the cell and of what's below it.
    for (spacing, row_after, bordered, word) in [(20, false, false, 2.0), (100, false, false, 10.0), (100, true, false, 10.0), (20, false, true, 8.0), (100, false, true, 16.0), (100, true, true, 16.0)] {
        let got = below(spacing, row_after, bordered);
        assert!((got - word).abs() < 0.1, "{spacing} {row_after} {bordered}: {got}, Word {word}");
    }
}
