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

#[test]
fn table_on_a_page_with_no_usable_height_still_gets_somewhere() {
    // A 0.1-inch page whose margins take the whole height: each page takes
    // the next line of the row instead of advancing by a fraction of a twip.
    let mut doc = Document::default();
    let sect = Arc::make_mut(&mut doc.final_section);
    sect.page_w = 2880;
    sect.page_h = 144;
    sect.margin_top = 72;
    sect.margin_bottom = 72;
    sect.margin_left = 720;
    sect.margin_right = 720;
    let mut table = Table::new(1, 1, 1440, Arc::default());
    table.rows[0].cells[0].blocks = vec![Block::para(Paragraph::new(&"word\n".repeat(20), Arc::default()))];
    doc.body = vec![Block::Table(Arc::new(table)), Block::para(Paragraph::default())];

    let layout = Engine::new().layout(&doc);
    assert!(layout.pages.len() <= 25, "{} pages", layout.pages.len());
}
