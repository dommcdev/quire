use std::sync::Arc;

use quire_layout::Engine;
use quire_model::*;

#[test]
fn damaged_cell_margins_do_not_add_pages_without_end() {
    // Issue #2's damaged .doc files carry 65280- and 33280-twip top/bottom
    // cell margins. Word reads cell margins as signed 16-bit twips and floors
    // negative padding at zero, as it already did for the side margins.
    for margin in [65280, 33280] {
        let mut doc = Document::default();
        let mut table = Table::new(1, 1, 4680, Arc::default());
        table.rows[0].cells[0].props.margins = Margins {
            top: Some(margin),
            left: Some(70),
            bottom: Some(margin),
            right: Some(70),
        };
        doc.body = vec![Block::Table(Arc::new(table)), Block::para(Paragraph::default())];

        let layout = Engine::new().layout(&doc);
        assert_eq!(layout.pages.len(), 1, "margin {margin}");
        assert!(layout.tables[0].bottom - layout.tables[0].top < 30.0, "margin {margin}");
    }
}

