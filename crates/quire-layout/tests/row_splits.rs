use std::sync::Arc;

use quire_layout::Engine;
use quire_model::*;

fn small_page_doc(height: Option<(i32, HeightRule)>) -> Document {
    let mut doc = Document::default();
    let sect = Arc::make_mut(&mut doc.final_section);
    sect.page_w = 6120;
    sect.page_h = 2880;
    sect.margin_top = 360;
    sect.margin_bottom = 360;
    sect.margin_left = 360;
    sect.margin_right = 360;
    let mut table = Table::new(1, 1, 5400, Arc::default());
    table.rows[0].props.height = height;
    table.rows[0].cells[0].blocks = vec![Block::para(Paragraph::new(&"line\n".repeat(14), Arc::default()))];
    doc.body = vec![Block::Table(Arc::new(table)), Block::para(Paragraph::default())];
    doc
}

#[test]
fn auto_and_zero_row_heights_are_automatic() {
    // Word (16.0.20729, mode 15): `hRule="auto"` with a value, and `exact`
    // or `atLeast` with value 0, all behave as automatic height — the row
    // splits across pages instead of being clipped or held to the value
    // (docs/research/word-row-splits.md rule 8).
    let automatic = Engine::new().layout(&small_page_doc(None)).pages.len();
    assert!(automatic > 1);
    for height in [(1800, HeightRule::Auto), (0, HeightRule::Exact), (0, HeightRule::AtLeast)] {
        let layout = Engine::new().layout(&small_page_doc(Some(height)));
        assert_eq!(layout.pages.len(), automatic, "{height:?}");
    }
}
