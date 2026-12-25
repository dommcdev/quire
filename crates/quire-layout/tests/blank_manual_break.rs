use quire_layout::{Engine, Item};
use quire_model::{Block, CharProps, Document, Paragraph};
use std::sync::Arc;

#[test]
fn blank_line_takes_break_size_even_after_larger_spaces() {
    let mut doc = Document::default();
    doc.body = ["", " ", "    "].map(|spaces| {
        let mut p = Paragraph::new(&format!("X\n{spaces}\nY"), Arc::new(CharProps { size: Some(22), ..Default::default() }));
        if !spaces.is_empty() {
            p.format_range(2, 2 + spaces.len(), &|c| c.size = Some(36));
        }
        Block::para(p)
    }).into();
    let layout = Engine::new().layout(&doc);
    let heights: Vec<_> = layout.pages[0].items.iter().map(|item| {
        let Item::Para(pp) = item else { panic!() };
        pp.layout.lines[1].height
    }).collect();
    // In Word modes 14 and 15, even four 18 pt spaces add 0 pt before an 11 pt break.
    assert_eq!(heights, [heights[0]; 3]);
}
