use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

#[test]
fn an_equal_grid_width_reuses_the_preceding_cell_width() {
    let mut engine = Engine::new();
    // Word PDF origins with an undeclared tcW. The second grid column
    // is one twip below, equal to or one above the first cell's width.
    for (first, second, margin, expected) in [
        (1620, 1397, 70, 149.30),
        (2150, 1928, 108, 170.30),
        (2070, 1849, 0, 171.86),
    ] {
        let mut t = Table::new(1, 2, first + second, Arc::default());
        t.grid = vec![first, second];
        t.props.fixed_layout = true;
        t.props.width = TblWidth {
            kind: WidthType::Dxa,
            w: first + second,
        };
        t.props.cell_spacing = Some(74);
        t.props.cell_margins.left = Some(margin);
        t.props.cell_margins.right = Some(margin);
        for (cell, text) in t.rows[0].cells.iter_mut().zip(["A", "B"]) {
            cell.props.width = TblWidth::default();
            cell.blocks = vec![Block::para(Paragraph::new(text, Arc::default()))];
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
        assert!((x - expected).abs() < 0.15, "{first}: {x} vs {expected}");
    }
}
