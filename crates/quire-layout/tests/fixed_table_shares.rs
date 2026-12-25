use quire_layout::Engine;
use quire_model::*;
use std::sync::Arc;

#[test]
fn fixed_tables_reserve_percentages_before_shrinking_the_other_columns() {
    // Word 11/14/15: 30%, 65 pt, and a 100 pt grid column. When shrinking,
    // each column keeps its 10.8 pt padding and one point for text.
    let mut t = Table::new(1, 3, 2000, Arc::default());
    t.props.fixed_layout = true;
    t.props.cell_margins.left = Some(108);
    t.props.cell_margins.right = Some(108);
    t.grid = vec![2000; 3];
    let cells = &mut t.rows[0].cells;
    cells[0].props.width = TblWidth {
        kind: WidthType::Pct,
        w: 1500,
    };
    cells[1].props.width = TblWidth {
        kind: WidthType::Dxa,
        w: 1300,
    };
    cells[2].props.width = TblWidth {
        kind: WidthType::Auto,
        w: 0,
    };
    let mut engine = Engine::new();
    for (w, expected) in [
        (0, [70.7, 65.07]),
        (4200, [63.0, 58.23]),
        (6000, [90.0, 82.83]),
    ] {
        t.props.width = TblWidth {
            kind: if w == 0 {
                WidthType::Auto
            } else {
                WidthType::Dxa
            },
            w,
        };
        let doc = Document {
            body: vec![Block::Table(Arc::new(t.clone()))],
            ..Default::default()
        };
        let layout = engine.layout(&doc);
        let edges = &layout.tables[0].edges;
        for (i, width) in expected.into_iter().enumerate() {
            assert!(
                (edges[i + 1] - edges[i] - width).abs() < 0.15,
                "tblW={w}: {edges:?}"
            );
        }
    }
}
