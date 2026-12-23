//! Text of a header or footer beside a floating table in it, measured in Word.

use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

/// The x and baselines of a header's (or footer's) paragraphs "Before", then "After" its two-row
/// floating table that fills the column.
fn lines(compat: u8, footer: bool, v_anchor: AnchorRel, y: i32) -> Vec<(f32, f32)> {
    let para = |text: &str| {
        let mut p = Paragraph::new(text, Arc::default());
        p.props.line = Some(LineSpacing::Exact(240));
        Block::para(p)
    };
    let mut table = Table::new(2, 1, 9360, Arc::default());
    table.props.float = Some(TableFloat { h_anchor: AnchorRel::Margin, v_anchor, x: 0, y, x_align: None, y_align: None, dist: [180, 180, 0, 0] });
    table.props.fixed_layout = true;
    for row in &mut table.rows {
        row.cells[0].blocks = vec![para("cell")];
    }
    let mut d = Document::default();
    Arc::make_mut(&mut d.settings).compat_mode = compat;
    let kind = if footer { HfKind::Footer } else { HfKind::Header };
    d.header_footers = Arc::new(vec![HeaderFooter { kind, blocks: vec![para("Before"), Block::Table(Arc::new(table)), para("After")] }]);
    let s = Arc::make_mut(&mut d.final_section);
    if footer { s.footers.default = Some(0) } else { s.headers.default = Some(0) }
    d.body = vec![para("Body")];
    let l = Engine::new().layout(&d);
    let page = &l.pages[0];
    page.hf_items.iter().filter_map(|i| if let Item::Para(p) = i && p.path.len() == 1 && matches!(p.story, Story::HeaderFooter(_)) { { let l = &p.layout.lines[0]; Some((p.x + l.left, p.oy + l.top + l.baseline)) } } else { None }).collect()
}

#[test]
fn before_word_2013_a_headers_text_ignores_its_floating_table() {
    for footer in [false, true] {
        let old = lines(14, footer, AnchorRel::Paragraph, 0);
        assert!((old[1].1 - old[0].1 - 12.0).abs() < 0.1, "right below the line before: {old:?}");
        let new = lines(15, footer, AnchorRel::Paragraph, 0);
        assert!(new[1].1 - old[0].1.min(new[0].1) > 30.0, "below the table: {new:?}");
    }
}

#[test]
fn a_table_at_the_top_of_the_page_leaves_the_footer_at_its_place() {
    let at_top = lines(15, true, AnchorRel::Page, 0);
    let below = lines(15, true, AnchorRel::Page, 7200);
    assert!((at_top[0].1 - below[0].1).abs() < 0.1, "{at_top:?} vs {below:?}");
}
