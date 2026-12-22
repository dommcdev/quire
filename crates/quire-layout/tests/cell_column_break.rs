use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

#[test]
fn cell_column_break_has_no_width_or_line_break() {
    // Word keeps both words on one line in one- and two-column sections.
    let mut engine = Engine::new();
    for columns in [1, 2] {
        let mut doc = Document::default();
        Arc::make_mut(&mut doc.final_section).columns = columns;
        let mut table = Table::new(1, 1, 3200, Arc::default());
        let text = format!("Left{COLUMN_BREAK}Right");
        table.rows[0].cells[0].blocks = vec![Block::para(Paragraph::new(&text, Arc::default()))];
        doc.body = vec![Block::Table(Arc::new(table))];
        let layout = engine.layout(&doc);
        let p = layout.pages[0]
            .items
            .iter()
            .find_map(|i| match i {
                Item::Para(p) => Some(p),
                _ => None,
            })
            .unwrap();
        assert_eq!(p.lines.len(), 1);
        let frags = &p.layout.frags;
        assert_eq!(frags.len(), 2);
        assert_eq!(frags[0].x + frags[0].w, frags[1].x);
    }
}
