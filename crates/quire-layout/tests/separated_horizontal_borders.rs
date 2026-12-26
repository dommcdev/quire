use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

#[test]
fn interior_rows_keep_both_inside_strokes_even_at_zero_spacing() {
    let mut engine = Engine::new();
    // Baselines relative to A in Word's three-row and two-row tables.
    for (spacing, expected) in [
        (0, &[0.0, 26.04, 52.08, 76.08][..]),
        (15, &[0.0, 27.48, 54.96, 80.52]),
        (100, &[0.0, 36.0, 69.96]),
    ] {
        let mut table = Table::new(expected.len() - 1, 1, 3200, Arc::default());
        table.props.cell_spacing = Some(spacing);
        table.props.borders = Some(Borders {
            top: Some(Border::single(8, Rgb(0))),
            bottom: Some(Border::single(16, Rgb(0))),
            between: Some(Border::single(24, Rgb(0))),
            ..Default::default()
        });
        for (row, text) in table.rows.iter_mut().zip(["A", "B", "C"]) {
            row.cells[0].blocks = vec![para(text)];
        }
        let mut doc = Document::default();
        doc.body = vec![Block::Table(Arc::new(table)), para("Z")];
        let layout = engine.layout(&doc);
        let tops: Vec<_> = layout.pages[0]
            .items
            .iter()
            .filter_map(|item| match item {
                Item::Para(p) => Some(p.line_top(0)),
                _ => None,
            })
            .collect();
        assert_eq!(tops.len(), expected.len());
        for (top, delta) in tops.iter().zip(expected) {
            assert!((top - tops[0] - delta).abs() < 0.1);
        }
    }
}

fn para(text: &str) -> Block {
    let mut p = Paragraph::new(text, Arc::default());
    p.props.line = Some(LineSpacing::Exact(400));
    p.props.space_before = Some(0);
    p.props.space_after = Some(0);
    Block::para(p)
}

#[test]
fn outer_cells_reserve_the_table_edge_but_draw_the_inside_stroke() {
    let green = Rgb(0x00ff00);
    let mut engine = Engine::new();
    // Word's baselines relative to the same text without a table.
    for (own, first, after) in [
        (None, 3.5, 29.0),
        (Some(Border::NONE), 2.5, 26.0),
        (Some(Border::single(12, Rgb(0))), 4.0, 29.0),
    ] {
        let mut table = Table::new(1, 1, 3200, Arc::default());
        table.props.cell_spacing = Some(15);
        table.props.borders = Some(Borders {
            top: Some(Border::single(8, Rgb(0xff0000))),
            bottom: Some(Border::single(16, Rgb(0x0000ff))),
            between: Some(Border::single(24, green)),
            ..Default::default()
        });
        let cell = &mut table.rows[0].cells[0];
        cell.props.borders.top = own;
        cell.props.borders.bottom = own;
        cell.blocks = vec![para("A")];
        let mut doc = Document::default();
        let margin = doc.final_section.margin_top as f32 / 20.0;
        doc.body = vec![Block::Table(Arc::new(table)), para("Z")];
        let layout = engine.layout(&doc);
        let items = &layout.pages[0].items;
        let tops: Vec<_> = items
            .iter()
            .filter_map(|i| match i {
                Item::Para(p) => Some(p.line_top(0) - margin),
                _ => None,
            })
            .collect();
        assert_eq!(tops, [first, after]);
        let strokes: Vec<_> = items
            .iter()
            .filter_map(|i| match i {
                Item::Line { color, y, h, .. } if *color == green => Some((*y - margin, *h)),
                _ => None,
            })
            .collect();
        if own.is_none() {
            assert_eq!(strokes, [(0.5, 3.0), (23.5, 3.0)]);
        } else {
            assert!(strokes.is_empty());
        }
    }
}
