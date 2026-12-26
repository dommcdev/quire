use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

#[test]
fn bahnschrift_matches_word_at_the_following_run() {
    // Word rasterizes Bahnschrift. Measure the Arial marker that follows
    // the bitmap, since the Calibri text layer has unrelated advances.
    let mut engine = Engine::new();
    for face in 0..4 {
        let props = Arc::new(CharProps {
            fonts: Fonts::all("Bahnschrift"),
            size: Some(40),
            bold: Some(face & 1 != 0),
            italic: Some(face & 2 != 0),
            ..Default::default()
        });
        for (text, width) in [("XZ", 22.32), ("XAAAAAAAAAAAAAAAAZ", 229.59)] {
            let mut p = Paragraph::new(text, props.clone());
            p.props.line = Some(LineSpacing::Multiple(1.0));
            let marker = CharProps {
                fonts: Fonts::all("Arial"),
                size: Some(12),
                ..Default::default()
            };
            p.text.push('|');
            p.runs.push(Run {
                end: p.text.len() as u32,
                props: Arc::new(marker),
            });
            let doc = Document {
                body: vec![Block::para(p)],
                ..Default::default()
            };
            let layout = engine.layout(&doc);
            let Item::Para(p) = &layout.pages[0].items[0] else {
                panic!()
            };
            let x = p.layout.xs[text.len()] - p.layout.xs[0];
            assert!((x - width).abs() < 0.2, "face {face}: {x}");
            let line = &p.layout.lines[0];
            assert!((line.ascent - 19.92).abs() < 0.12);
            assert!((line.height - 24.0).abs() < 0.12);
        }
    }
}
