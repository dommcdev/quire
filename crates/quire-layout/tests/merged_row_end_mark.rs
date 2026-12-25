use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

#[test]
fn fully_merged_rows_measure_the_first_cells_end_mark() {
    let para = |text, line| {
        let mut p = Paragraph::new(text, Arc::default());
        p.props.line = Some(LineSpacing::Exact(line));
        p.props.space_before = Some(0);
        p.props.space_after = Some(0);
        Block::para(p)
    };
    for (left, right, word) in [(560, 240, 52.0), (240, 560, 36.0)] {
        let mut table = Table::new(2, 2, 7200, Arc::default());
        table.props.borders = None;
        for (ri, row) in table.rows.iter_mut().enumerate() {
            for (ci, cell) in row.cells.iter_mut().enumerate() {
                cell.props.v_merge = if ri == 0 {
                    VMerge::Restart
                } else {
                    VMerge::Continue
                };
                cell.blocks = vec![if ri == 0 {
                    para("A", 240)
                } else {
                    para("", [left, right][ci])
                }];
            }
        }
        let doc = Document {
            body: vec![
                para("S", 240),
                Block::Table(Arc::new(table)),
                para("S", 240),
            ],
            ..Default::default()
        };
        let layout = Engine::new().layout(&doc);
        let tops: Vec<_> = layout.pages[0]
            .items
            .iter()
            .filter_map(|it| match it {
                Item::Para(p) if p.layout.shaped.text == "S" => Some(p.line_top(0)),
                _ => None,
            })
            .collect();
        // Word modes 11, 14 and 15: 12 pt marker + 12 pt restart + first continuation mark.
        assert!((tops[1] - tops[0] - word).abs() < 0.1, "{tops:?}");
    }
}
