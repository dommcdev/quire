use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

#[test]
fn character_spacing_is_added_after_width_scaling() {
    let mut doc = Document::default();
    doc.body.clear();
    for scale in [50, 150, 200] {
        for spacing in [0, 20, -10] {
            let props = CharProps {
                fonts: Fonts::all("Arial"),
                size: Some(24),
                scale: Some(scale),
                spacing: Some(spacing),
                ..Default::default()
            };
            doc.body
                .push(Block::para(Paragraph::new("nnnnnnnnnnX", Arc::new(props))));
        }
    }
    let layout = Engine::new().layout(&doc);
    let offsets: Vec<f32> = layout.pages[0]
        .items
        .iter()
        .filter_map(|item| {
            let Item::Para(p) = item else { return None };
            Some(p.layout.advs[..10].iter().sum())
        })
        .collect();
    assert_eq!(offsets.len(), 9);
    // Word PDF: distance to X after ten n's, in points, at 50%, 150% and 200%.
    for (actual, word) in offsets.into_iter().zip([
        33.48, 43.32, 28.44, 100.19, 109.94, 95.18, 133.49, 143.40, 128.52,
    ]) {
        assert!((actual - word).abs() < 0.3, "{actual} vs {word}");
    }
}
