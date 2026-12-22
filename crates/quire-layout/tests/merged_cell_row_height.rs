use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

#[test]
fn merged_content_constrains_the_span_instead_of_the_first_row() {
    let mut table = Table::new(3, 2, 6000, Arc::default());
    table.props.borders = None;
    for (ri, row) in table.rows.iter_mut().enumerate() {
        row.cells[0].props.v_merge = if ri == 0 {
            VMerge::Restart
        } else {
            VMerge::Continue
        };
        for (ci, cell) in row.cells.iter_mut().enumerate() {
            let mut p = Paragraph::new(
                "X",
                Arc::new(CharProps {
                    size: Some(8),
                    ..Default::default()
                }),
            );
            p.props.line = Some(LineSpacing::Exact(if ci == 0 { 600 } else { 100 }));
            p.props.space_before = Some(0);
            p.props.space_after = Some(160);
            cell.blocks = vec![Block::para(p)];
        }
    }
    let doc = Document {
        body: vec![Block::Table(Arc::new(table))],
        ..Default::default()
    };
    let layout = Engine::new().layout(&doc);
    let tops: Vec<_> = layout.pages[0]
        .items
        .iter()
        .filter_map(|it| match it {
            Item::Para(p) if p.x > 200.0 => Some(p.line_top(0)),
            _ => None,
        })
        .collect();
    // Word's unmerged column baselines: 77.08, 90.06 and 103.14 pt in modes 14 and 15.
    assert_eq!(tops.len(), 3);
    assert!((tops[1] - tops[0] - 12.98).abs() < 0.1, "{tops:?}");
    assert!((tops[2] - tops[0] - 26.06).abs() < 0.1, "{tops:?}");
}
