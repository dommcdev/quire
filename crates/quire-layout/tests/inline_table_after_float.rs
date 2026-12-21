use quire_layout::Engine;
use quire_model::*;
use std::sync::Arc;

#[test]
fn inline_table_clears_floating_table_and_bottom_spacing() {
    let mut doc = Document::default();
    let mut inline = Table::new(1, 1, 9360, Arc::default());
    inline.props.borders = None;
    inline.rows[0].props.height = Some((600, HeightRule::Exact));
    let mut floating = inline.clone();
    floating.props.float = Some(TableFloat {
        h_anchor: AnchorRel::Margin,
        v_anchor: AnchorRel::Paragraph,
        x: 0,
        y: 1,
        x_align: None,
        y_align: None,
        dist: [0, 0, 0, 43],
    });
    doc.body.push(Block::Table(Arc::new(floating)));
    doc.body.push(Block::Table(Arc::new(inline)));
    let layout = Engine::new().layout(&doc);
    // Word's text baselines were 32.16 pt apart for a 30 pt row and 43 twips of clearance.
    let delta = layout.tables[1].top - layout.tables[0].top;
    assert!((delta - 32.16).abs() < 0.05, "{delta}");
}
