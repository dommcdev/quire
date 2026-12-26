use quire_layout::Engine;
use quire_model::*;
use std::sync::Arc;

#[test]
fn a_grid_span_preserves_the_narrow_columns_minimum() {
    // Word mode 15: offsets of the second and third cell text in a
    // complete row below a merged pair, with equal 108-twip margins.
    let mut engine = Engine::new();
    for (width, second, third) in [
        (0, 11.76, 141.87),
        (3000, 11.76, 73.92),
        (6000, 11.76, 139.95),
        (8000, 15.48, 186.39),
    ] {
        let mut table = Table::new(3, 3, 6000, Arc::default());
        table.props.fixed_layout = true;
        table.props.borders = None;
        table.props.cell_margins.left = Some(108);
        table.props.cell_margins.right = Some(108);
        if width > 0 {
            table.props.width = TblWidth {
                kind: WidthType::Dxa,
                w: width,
            };
        }
        table.grid = vec![150, 2600, 3250];
        for row in &mut table.rows {
            for (cell, &w) in row.cells.iter_mut().zip(&table.grid) {
                cell.props.width = TblWidth {
                    kind: WidthType::Dxa,
                    w,
                };
            }
        }
        let cells = &mut table.rows[0].cells;
        cells.remove(1);
        cells[0].props.grid_span = 2;
        cells[0].props.width.w = 2750;
        let mut doc = Document {
            body: vec![Block::Table(Arc::new(table))],
            ..Default::default()
        };
        Arc::make_mut(&mut doc.settings).compat_mode = 15;
        let layout = engine.layout(&doc);
        let edges = &layout.tables[0].edges;
        for (i, x) in [(1, second), (2, third)] {
            assert!((edges[i] - edges[0] - x).abs() < 0.15, "{width}: {edges:?}");
        }
    }
}
