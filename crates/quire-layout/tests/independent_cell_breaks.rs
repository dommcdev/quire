use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

#[test]
fn split_row_resumes_both_paragraphs_at_the_top() {
    // Word 15 mode, 50pt of room: the first paragraphs take 36 and 24pt.
    // Both three-line widow groups start at the 72pt margin on page two.
    let mut table = Table::new(1, 2, 8000, Arc::default());
    table.props.borders = None;
    for (cell, texts) in table.rows[0]
        .cells
        .iter_mut()
        .zip([["A\nB", "C\nD\nE"], ["F", "G\nH\nI"]])
    {
        cell.blocks = texts
            .into_iter()
            .map(|text| {
                let mut p = Paragraph::new(text, Arc::default());
                p.props.line = Some(LineSpacing::Exact(240));
                p.props.space_after = Some(240);
                p.props.widow_control = Some(true);
                Block::para(p)
            })
            .collect();
    }
    let mut doc = Document {
        body: vec![Block::Table(Arc::new(table))],
        ..Default::default()
    };
    Arc::make_mut(&mut doc.settings).compat_mode = 15;
    let section = Arc::make_mut(&mut doc.final_section);
    section.page_h = section.margin_top + section.margin_bottom + 1000;
    let layout = Engine::new().layout(&doc);
    let starts: Vec<_> = layout.pages[1]
        .items
        .iter()
        .filter_map(|it| match it {
            Item::Para(p) => Some((p.lines.len(), p.oy + p.layout.lines[0].top)),
            _ => None,
        })
        .collect();
    assert_eq!(starts, [(3, 72.0), (3, 72.0)]);
}
