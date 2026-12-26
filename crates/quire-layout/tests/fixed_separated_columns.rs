use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

#[test]
fn fixed_columns_shrink_only_the_room_inside_margins_and_strokes() {
    let mut engine = Engine::new();
    // Word's B origin in points, with 80 and 120 pt cells in a 200 pt table.
    for (spacing, margin, stroke, expected) in [
        (60, 300, 0, 151.58),
        (100, 200, 16, 150.98),
        (160, 70, 0, 149.18),
        (160, 300, 16, 151.46),
        (240, 200, 16, 149.66),
    ] {
        let mut t = Table::new(1, 2, 4000, Arc::default());
        t.props.fixed_layout = true;
        t.props.width = TblWidth {
            kind: WidthType::Dxa,
            w: 4000,
        };
        t.props.cell_spacing = Some(spacing);
        t.props.cell_margins.left = Some(margin);
        t.props.cell_margins.right = Some(margin);
        t.grid = vec![1600, 2400];
        for (i, cell) in t.rows[0].cells.iter_mut().enumerate() {
            cell.props.width = TblWidth {
                kind: WidthType::Dxa,
                w: t.grid[i],
            };
            if stroke > 0 {
                let side = Some(Border::single(stroke, Rgb(0)));
                cell.props.borders.left = side;
                cell.props.borders.right = side;
            }
            cell.blocks = vec![Block::para(Paragraph::new(["A", "B"][i], Arc::default()))];
        }
        let mut doc = Document::default();
        let settings = Arc::make_mut(&mut doc.settings);
        (settings.compat_mode, settings.no_compat_mode) = (14, false);
        Arc::make_mut(&mut doc.final_section).margin_left = 1440;
        doc.body = vec![Block::Table(Arc::new(t))];
        let layout = engine.layout(&doc);
        let x = layout.pages[0]
            .items
            .iter()
            .find_map(|item| match item {
                Item::Para(p) if &*p.layout.shaped.text == "B" => Some(p.x),
                _ => None,
            })
            .unwrap();
        assert!((x - expected).abs() < 0.15, "{spacing}: {x} vs {expected}");
    }
}
