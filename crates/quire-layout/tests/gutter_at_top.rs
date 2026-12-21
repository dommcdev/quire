//! A gutter at the top of the page moves the text down, not right (measured in Word: with 1in
//! margins and a half inch top gutter the first line starts 72pt from the left, 108pt down).

use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

fn text_origin(gutter_at_top: bool) -> (f32, f32) {
    let mut d = Document { body: vec![Block::para(Paragraph::new("Text", Arc::default()))], ..Default::default() };
    Arc::make_mut(&mut d.final_section).gutter = 720;
    Arc::make_mut(&mut d.settings).gutter_at_top = gutter_at_top;
    let l = Engine::new().layout(&d);
    l.pages[0].items.iter().find_map(|i| if let Item::Para(p) = i { Some((p.x, p.top())) } else { None }).expect("a paragraph")
}

#[test]
fn top_gutter_moves_text_down() {
    assert_eq!(text_origin(true), (72.0, 108.0));
    assert_eq!(text_origin(false), (108.0, 72.0));
}
