use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

/// The lines of a paragraph with an object `width` points wide in the 468pt wide column, and `text` after it.
fn lines(width: i64, text: &str, mode: u16, embedded: bool) -> usize {
    let source_xml = embedded.then(|| "<w:object><o:OLEObject/></w:object>".into());
    let object = Image { media: "a".into(), cx: width * 12_700, cy: 254_000, alt: None, crop: [0.0; 4], adjust: Default::default(), anchor: None, source_xml };
    let mut p = Paragraph::new(text, Default::default());
    p.insert_object(0, Inline::Image(object), &Default::default());
    let mut doc = Document { body: vec![Block::para(p)].into(), ..Default::default() };
    Arc::make_mut(&mut doc.settings).compat_mode = mode;
    let l = Engine::new().layout(&doc);
    let Some(Item::Para(p)) = l.pages[0].items.iter().find(|i| matches!(i, Item::Para(_))) else { unreachable!() };
    p.layout.lines.len()
}

#[test]
fn a_space_after_an_embedded_object_wider_than_its_line_is_on_the_next_before_word_2013() {
    assert_eq!(lines(500, " ", 12, true), 2);
    assert_eq!(lines(400, " ", 12, true), 1);
    assert_eq!(lines(500, " ", 15, true), 1);
    assert_eq!(lines(500, " ", 12, false), 1);
    assert_eq!(lines(500, "", 12, true), 1);
}
