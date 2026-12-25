//! A floating table in a cell never starts above the cell's text area, however far up its offset
//! puts it, and the cell's text goes on around it (measured in Word, modes 11, 14 and 15).

use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

fn para(text: &str) -> Block {
    let mut p = Paragraph::new(text, Arc::default());
    p.props = ParaProps { line: Some(LineSpacing::Exact(300)), space_before: Some(0), space_after: Some(0), ..Default::default() };
    Block::para(p)
}

/// How far below the cell's first text area line the floating table's text is, with `before`
/// paragraphs above its anchor, and the height of the cell's row.
fn cell(mode: u32, before: usize, v_anchor: AnchorRel, y: i32) -> (i32, i32) {
    let mut inner = Table::new(1, 1, 3000, Arc::default());
    inner.props.float = Some(TableFloat { x: 0, y, x_align: None, y_align: None, h_anchor: AnchorRel::Margin, v_anchor, dist: [180, 180, 0, 0] });
    inner.props.borders = None;
    inner.rows[0].props.height = Some((1200, HeightRule::Exact));
    inner.rows[0].cells[0].blocks = vec![para("in")];
    let mut outer = Table::new(1, 2, 8000, Arc::default());
    outer.props.borders = None;
    outer.rows[0].cells[0].blocks = vec![para("beside")];
    outer.rows[0].cells[1].blocks = (0..before).map(|_| para("before")).chain([Block::Table(Arc::new(inner)), para("after")]).collect();
    let mut doc = Document::default();
    Arc::make_mut(&mut doc.settings).compat_mode = mode as _;
    doc.body = vec![para("top"), para("top"), Block::Table(Arc::new(outer))];
    let layout = Engine::new().layout(&doc);
    let y = |text: &str| layout.pages[0].items.iter().find_map(|it| match it {
        Item::Para(p) if p.layout.shaped.text == *text => Some(p.oy),
        _ => None,
    });
    let t = layout.tables.iter().map(|t| t.bottom - t.top).fold(0.0, f32::max);
    ((y("in").unwrap() - y("beside").unwrap()).round() as i32, t.round() as i32)
}

#[test]
fn a_floating_table_starts_no_higher_than_its_cells_text() {
    for mode in [11, 14, 15] {
        for y in [-100, -5643] {
            assert_eq!(cell(mode, 0, AnchorRel::Paragraph, y), (0, 60), "mode {mode}, {y}");
            assert_eq!(cell(mode, 0, AnchorRel::Page, y), (0, 60), "mode {mode}, {y} from the page");
            assert_eq!(cell(mode, 0, AnchorRel::Margin, y), (0, 60), "mode {mode}, {y} from the margin");
        }
        // Up past the text before it, but no higher than the cell's.
        assert_eq!(cell(mode, 3, AnchorRel::Paragraph, -300).0, 30);
        assert_eq!(cell(mode, 3, AnchorRel::Paragraph, -5643).0, 0);
    }
}
