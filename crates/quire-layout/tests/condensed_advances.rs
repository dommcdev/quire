use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

#[test]
fn negative_spacing_stops_each_scaled_letter_at_zero() {
    let mut doc = Document::default();
    doc.body.clear();
    for position in [-5, 5] {
        let props = CharProps {
            fonts: Fonts::all("Calibri"),
            size: Some(22),
            scale: Some(50),
            spacing: Some(-40),
            position: Some(position),
            ..Default::default()
        };
        doc.body
            .push(Block::para(Paragraph::new("iiiWiiom", Arc::new(props))));
    }
    let layout = Engine::new().layout(&doc);
    let mut count = 0;
    for item in &layout.pages[0].items {
        let Item::Para(p) = item else { continue };
        count += 1;
        // Word DOC and mode 11 DOCX: first i and W at 78.38, o at 81.27,
        // m at 82.23, following run at 84.62 pt for both baseline shifts.
        let l = &p.layout;
        assert_eq!(l.xs[3], l.xs[0]);
        assert!((l.xs[6] - l.xs[0] - 2.89).abs() < 0.15);
        assert!((l.xs[7] - l.xs[0] - 3.85).abs() < 0.15);
        assert!((l.advs.iter().sum::<f32>() - 6.24).abs() < 0.15);
        assert!(l.frags.iter().any(|f| f.bytes.start == 3 && f.x == l.xs[0]));
    }
    assert_eq!(count, 2);
}
