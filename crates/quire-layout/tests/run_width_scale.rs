use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

#[test]
fn invalid_character_width_uses_normal_width() {
    let mut doc = Document::default();
    doc.body = [0, 1, 100, 600, 601]
        .into_iter()
        .map(|scale| {
            Block::para(Paragraph::new(
                "Wide",
                Arc::new(CharProps {
                    fonts: Fonts::all("Arial"),
                    size: Some(24),
                    scale: Some(scale),
                    ..Default::default()
                }),
            ))
        })
        .collect();
    let layout = Engine::new().layout(&doc);
    let widths: Vec<_> = layout.pages[0]
        .items
        .iter()
        .filter_map(|item| {
            let Item::Para(p) = item else { return None };
            let line = &p.layout.lines[0];
            Some(line.right - line.left)
        })
        .collect();
    // Word PDF advances in points at 12pt Arial, in the same order.
    assert_eq!(widths.len(), 5);
    for (actual, expected) in widths.into_iter().zip([27.4, 0.4, 27.4, 164.02, 27.4]) {
        assert!((actual - expected).abs() < 0.2, "{actual} vs {expected}");
    }
}
