use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

#[test]
fn line_clearing_a_page_filling_float_moves_to_the_next_page() {
    let mut doc = Document::default();
    Arc::make_mut(&mut doc.settings).compat_mode = 15;
    doc.final_section = Arc::new(Section {
        page_w: 11906,
        page_h: 8391,
        margin_top: 1440,
        margin_bottom: 1440,
        margin_left: 1440,
        margin_right: 1440,
        ..Section::default()
    });
    let mut table = Table::new(15, 1, 9016, Arc::default());
    table.props.borders = None;
    table.props.float = Some(TableFloat {
        h_anchor: AnchorRel::Margin,
        v_anchor: AnchorRel::Paragraph,
        x: 0,
        y: 1,
        x_align: None,
        y_align: None,
        dist: [180, 180, 0, 0],
    });
    for row in &mut table.rows {
        row.props.height = Some((1100, HeightRule::Exact));
    }
    doc.body = vec![
        Block::Table(Arc::new(table)),
        Block::para(Paragraph::new("Next", Arc::default())),
    ];
    let layout = Engine::new().layout(&doc);
    // Word fits five 55pt rows in each 275.55pt body, then starts page four at 72pt.
    assert_eq!(layout.pages.len(), 4);
    assert_eq!(layout.tables.len(), 3);
    assert!(layout.pages[3]
        .items
        .iter()
        .any(|it| matches!(it, Item::Para(p) if (p.oy - 72.0).abs() < 0.1)));
}
