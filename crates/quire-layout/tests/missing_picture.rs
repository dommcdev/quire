//! A picture Word can't load (a link whose target is gone, a missing part) prints as a hairline
//! frame with a small icon and a message in 1.2pt Tahoma, whatever the picture's size.

use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

/// The stand-in's items for a picture `width` × 75pt whose blip is `blip`, and its frame's corner.
fn stand_in(width: f32, blip: &str) -> (Vec<Item>, f32, f32) {
    let mut p = Paragraph::new("", Arc::default());
    let img = Image {
        media: "".into(),
        cx: units::pt_to_emu(width),
        cy: units::pt_to_emu(75.0),
        alt: None,
        crop: [0.0; 4],
        adjust: Default::default(),
        anchor: None,
        source_xml: Some(format!("<w:drawing><a:blip {blip}/></w:drawing>").into()),
    };
    p.insert_object(0, Inline::Image(img), &Arc::default());
    let mut d = Document::default();
    d.body = vec![Block::Para(Arc::new(p))].into();
    let l = Engine::new().layout(&d);
    l.pages[0]
        .items
        .iter()
        .find_map(|it| match it {
            Item::Shape { x, y, text, .. } => Some((text[0].items.clone(), *x, *y)),
            _ => None,
        })
        .expect("a stand-in")
}

fn labels(items: &[Item]) -> Vec<(f32, f32, f32, String)> {
    items
        .iter()
        .filter_map(|it| match it {
            Item::Label { x, baseline, text, style } => Some((*x, *baseline, style.size, text.to_string())),
            _ => None,
        })
        .collect()
}

#[test]
fn unloadable_pictures_print_a_frame_and_a_message() {
    let (items, x, y) = stand_in(150.0, "r:link=\"rId5\"");
    assert_eq!(items.iter().filter(|i| matches!(i, Item::Line { .. })).count(), 4);
    let text = labels(&items);
    assert_eq!(text.len(), 1, "{text:?}");
    assert!(text[0].3.starts_with("The linked image cannot be displayed."));
    // Word: the message starts 3.24pt in, its baseline 2.04pt down, at 1.2pt.
    assert!((text[0].0 - x - 3.24).abs() < 0.01 && (text[0].1 - y - 2.04).abs() < 0.01 && (text[0].2 - 1.2).abs() < 0.01);

    // In a 20pt wide frame Word wraps it to six lines, 1.45pt apart.
    let text = labels(&stand_in(20.0, "r:link=\"rId5\"").0);
    assert_eq!(text.len(), 6, "{text:?}");
    assert!((text[1].1 - text[0].1 - 1.45).abs() < 0.01);

    // An embedded picture whose part is missing says so.
    let text = labels(&stand_in(150.0, "r:embed=\"rId5\"").0);
    assert_eq!(text[0].3, "The picture can't be displayed.");
}
