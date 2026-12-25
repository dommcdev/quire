use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

#[test]
fn missing_greek_and_cyrillic_take_the_requested_face_of_cambria() {
    // Distance to a following H in Word, 100 pt, modes 11, 14 and 15.
    let mut engine = Engine::new();
    for (bold, italic, greek, cyrillic) in [
        (false, false, 117.84, 148.11),
        (true, false, 125.31, 153.87),
        (false, true, 111.48, 142.23),
        (true, true, 119.07, 147.27),
    ] {
        for (text, word) in [("Αβ", greek), ("Жд", cyrillic)] {
            let run = CharProps {
                fonts: Fonts::all("Amasis MT Pro Black"),
                size: Some(200),
                bold: Some(bold),
                italic: Some(italic),
                ..Default::default()
            };
            let doc = Document {
                body: vec![Block::para(Paragraph::new(text, Arc::new(run)))],
                ..Default::default()
            };
            let layout = engine.layout(&doc);
            let line = layout.pages[0]
                .items
                .iter()
                .find_map(|i| {
                    if let Item::Para(p) = i {
                        p.layout.lines.first()
                    } else {
                        None
                    }
                })
                .unwrap();
            let width = line.right - line.left;
            assert!(
                (width - word).abs() < 0.3,
                "{text} bold={bold} italic={italic}: {width}"
            );
        }
    }
}
