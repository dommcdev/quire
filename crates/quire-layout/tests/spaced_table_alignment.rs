use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

#[test]
fn right_aligned_spaced_tables_use_the_outer_cell_edges() {
    // Word: first text x with 5.4 pt margins. Compare 2 pt cell borders
    // overriding the table with a 3 pt left edge and a 1 pt right edge.
    let mut engine = Engine::new();
    for (mode, fixed, full, asymmetric, zero) in [
        (11, 262.85, 72.02, 264.89, 255.41),
        (14, 262.85, 72.02, 264.89, 255.41),
        (15, 250.49, 84.38, 251.93, 246.41),
    ] {
        for (kind, w, spacing, own, expected) in [
            (WidthType::Dxa, 6000, 40, true, fixed),
            (WidthType::Pct, 5000, 40, true, full),
            (WidthType::Dxa, 6000, 40, false, asymmetric),
            (WidthType::Dxa, 6000, 0, false, zero),
        ] {
            let mut doc = Document::default();
            Arc::make_mut(&mut doc.settings).compat_mode = mode;
            let section = Arc::make_mut(&mut doc.final_section);
            section.page_w = 12240;
            section.margin_left = 1440;
            section.margin_right = 1440;
            let mut t = Table::new(1, 3, 6000, Arc::default());
            t.props.fixed_layout = true;
            t.props.align = Some(Align::Right);
            t.props.width = TblWidth { kind, w };
            t.props.cell_spacing = Some(spacing);
            t.props.cell_margins.left = Some(108);
            t.props.cell_margins.right = Some(108);
            let b = Some(Border::single(8, Rgb(0)));
            t.props.borders = Some(Borders {
                left: if own {
                    b
                } else {
                    Some(Border::single(24, Rgb(0)))
                },
                right: b,
                inside_v: b,
                ..Default::default()
            });
            t.grid = vec![1600, 2400, 2000];
            for (cell, &width) in t.rows[0].cells.iter_mut().zip(&t.grid) {
                cell.props.width = TblWidth {
                    kind: WidthType::Dxa,
                    w: width,
                };
                cell.props.borders.left = own.then(|| Border::single(16, Rgb(0)));
                cell.props.borders.right = cell.props.borders.left;
                cell.blocks = vec![Block::para(Paragraph::new("A", Arc::default()))];
            }
            doc.body = vec![Block::Table(Arc::new(t))];
            let layout = engine.layout(&doc);
            let x = layout.pages[0]
                .items
                .iter()
                .find_map(|i| match i {
                    Item::Para(p) => Some(p.x),
                    _ => None,
                })
                .unwrap();
            assert!((x - expected).abs() < 0.12, "{mode} {w}: {x} vs {expected}");
        }
    }
}
