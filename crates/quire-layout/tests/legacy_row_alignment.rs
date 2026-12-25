use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

#[test]
fn legacy_word_aligns_each_row_separately() {
    for (mode, expected) in [(14, [90.02, 126.50, 180.98]), (15, [90.50; 3])] {
        let mut doc = Document::default();
        Arc::make_mut(&mut doc.settings).compat_mode = mode;
        let mut t = Table::new(3, 1, 7200, Arc::default());
        t.props.borders = None;
        t.props.indent = Some(360);
        t.props.cell_margins.left = Some(10);
        t.props.cell_margins.right = Some(10);
        for (row, align) in t.rows.iter_mut().zip([Align::Left, Align::Center, Align::Right]) {
            row.props.align = Some(align);
            row.cells[0].blocks = vec![Block::para(Paragraph::new("Text", Arc::default()))];
        }
        doc.body = vec![Block::Table(Arc::new(t))];
        let layout = Engine::new().layout(&doc);
        let xs: Vec<_> = layout.pages[0].items.iter().filter_map(|it| match it { Item::Para(p) => Some(p.x), _ => None }).collect();
        assert_eq!(xs.len(), 3);
        for (x, word) in xs.iter().zip(expected) {
            assert!((x - word).abs() < 0.1, "mode {mode}: {xs:?}");
        }
    }
}
