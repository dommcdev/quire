use quire_layout::Engine;
use quire_model::*;
use std::sync::Arc;

#[test]
fn merged_word_raises_column_minimums_in_grid_order() {
    let mut engine = Engine::new();
    // Word mode 15: distances between the A, B and D origins on the
    // divided row when the table is squeezed to its minimum width.
    for (widths, counts, letters, expected) in [
        ([60, 60], [1, 1], 6, [21.0, 15.0]),
        ([60, 60], [1, 1], 18, [60.0, 48.0]),
        ([60, 60], [2, 4], 18, [57.0, 51.0]),
        ([84, 36], [2, 4], 18, [77.04, 30.96]),
    ] {
        let mut table = Table::new(2, 3, 4800, Arc::default());
        table.props.width = TblWidth {
            kind: WidthType::Dxa,
            w: 20,
        };
        table.props.fixed_layout = false;
        table.props.cell_margins.left = Some(0);
        table.props.cell_margins.right = Some(0);
        table.props.borders = None;
        table.grid = vec![widths[0] * 20, widths[1] * 20, 2400];
        let cell = |width, span, text: &str, count| {
            let mut c = table.rows[0].cells[0].clone();
            c.props.grid_span = span;
            c.props.width = TblWidth {
                kind: WidthType::Dxa,
                w: width * 20,
            };
            c.blocks = vec![Block::para(Paragraph::new(
                &text.repeat(count),
                Arc::new(CharProps {
                    fonts: Fonts::all("Courier New"),
                    size: Some(20),
                    ..Default::default()
                }),
            ))];
            c
        };
        let merged = vec![cell(120, 2, "M", letters), cell(120, 1, "Z", 1)];
        let split = vec![
            cell(widths[0], 1, "A", counts[0]),
            cell(widths[1], 1, "B", counts[1]),
            cell(120, 1, "D", 1),
        ];
        table.rows[0].cells = merged;
        table.rows[1].cells = split;
        let doc = Document {
            body: vec![Block::Table(Arc::new(table))],
            ..Default::default()
        };
        let layout = engine.layout(&doc);
        let edges = &layout.tables[0].edges;
        for (pair, want) in edges.windows(2).zip(expected) {
            assert!(
                (pair[1] - pair[0] - want).abs() < 0.15,
                "{edges:?} vs {expected:?}"
            );
        }
    }
}
