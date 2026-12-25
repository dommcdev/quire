use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

#[test]
fn later_header_at_page_start_suppresses_repeats_in_legacy_word() {
    // Word: the fifth row starts at y=86.68 or 166.75, two 40 pt headers apart.
    for (mode, later, offset) in [(11, 4, 0.0), (14, 4, 0.0), (14, 5, 80.0), (15, 4, 80.0)] {
        let mut t = Table::new(8, 1, 6000, Arc::default());
        t.props.borders = None;
        for (i, row) in t.rows.iter_mut().enumerate() {
            row.props.header = i < 2 || i == later;
            row.props.height = Some((800, HeightRule::Exact));
            row.props.cant_split = true;
            row.cells[0].blocks = vec![Block::para(Paragraph::new("Text", Arc::default()))];
        }
        let mut doc = Document { body: vec![Block::Table(Arc::new(t))], ..Default::default() };
        Arc::make_mut(&mut doc.settings).compat_mode = mode;
        let s = Arc::make_mut(&mut doc.final_section);
        (s.page_h, s.margin_top, s.margin_bottom) = (6280, 1440, 1440);
        let layout = Engine::new().layout(&doc);
        let y = layout.pages[1].items.iter().find_map(|it| match it {
            Item::Para(p) if p.path[1] == 4 => Some(p.oy),
            _ => None,
        }).unwrap();
        assert!((y - 72.0 - offset).abs() < 0.1, "mode {mode}: {y}");
    }
}
