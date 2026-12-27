use quire_layout::Engine;
use quire_model::*;
use std::sync::Arc;

#[test]
fn undivided_span_keeps_one_cells_minimum_and_padding() {
    let mut engine = Engine::new();
    // Word mode 15, 468 pt body. A and B start at 77.42 and either
    // 404.95 or 290.33 pt, regardless of the grid lines within A.
    for span in 1..=3 {
        for (count, expected) in [(10, 327.53), (60, 212.91)] {
            let mut t = Table::new(1, 3, 10550, Arc::default());
            t.props.width = TblWidth {
                kind: WidthType::Auto,
                w: 0,
            };
            t.props.fixed_layout = false;
            t.props.borders = None;
            t.props.cell_margins.left = Some(108);
            t.props.cell_margins.right = Some(108);
            t.grid = vec![6550 / span as i32; span];
            t.grid.extend([2000, 2000]);
            for (i, cell) in t.rows[0].cells.iter_mut().enumerate() {
                cell.props.width = TblWidth {
                    kind: WidthType::Dxa,
                    w: [6550, 2000, 2000][i],
                };
                if i == 0 {
                    cell.props.grid_span = span as u16;
                    cell.props.extra = Some("<w:noWrap/>".into());
                }
                let text = ["A", "B", "C"][i].repeat(if i == 1 { count } else { 1 });
                cell.blocks = vec![Block::para(Paragraph::new(
                    &text,
                    Arc::new(CharProps {
                        fonts: Fonts::all("Courier New"),
                        size: Some(20),
                        ..Default::default()
                    }),
                ))];
            }
            let mut doc = Document::default();
            let settings = Arc::make_mut(&mut doc.settings);
            (settings.compat_mode, settings.no_compat_mode) = (15, false);
            let section = Arc::make_mut(&mut doc.final_section);
            section.margin_left = 1440;
            section.margin_right = 1440;
            doc.body = vec![Block::Table(Arc::new(t))];
            let layout = engine.layout(&doc);
            let edges = &layout.tables[0].edges;
            let width = edges[span] - edges[0];
            assert!((width - expected).abs() < 0.15, "{span} / {count}: {width}");
        }
    }
}
