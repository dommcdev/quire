use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

/// A default tab stop of 0 gives tabs no width; one of 5 twips, a quarter point each (measured in
/// Word).
#[test]
fn default_tabs_can_have_no_width() {
    let end = |tab: i32, text: &str| {
        let mut doc = Document { body: vec![Block::para(Paragraph::new(text, Arc::default()))], ..Default::default() };
        Arc::make_mut(&mut doc.settings).default_tab = tab;
        let pos = Pos { story: Story::Body, path: [0].into_iter().collect(), offset: text.len() as u32 };
        Engine::new().layout(&doc).caret(&pos, None).unwrap().1
    };
    assert!((end(0, "H\t\t\t\tH") - end(0, "HH")).abs() < 0.05);
    assert!((end(5, "\t\t\t\tH") - end(5, "H") - 1.0).abs() < 0.05);
    assert!((end(720, "\t\tH") - end(720, "H") - 72.0).abs() < 0.05);
}
