use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

/// Word downloads Montserrat; without it, its stand-in takes its widths and line height ("Page" is
/// 25.9 pt wide at 10 pt in Word's PDF).
#[test]
fn text_in_montserrat_is_as_wide_as_in_word() {
    let props = Arc::new(CharProps { fonts: Fonts::all("Montserrat"), size: Some(20), ..Default::default() });
    let d = Document { body: vec![Block::para(Paragraph::new("Page", props))], ..Default::default() };
    let l = Engine::new().layout(&d);
    let Item::Para(p) = &l.pages[0].items[0] else { panic!("expected a paragraph") };
    let line = &p.layout.lines[0];
    assert!((line.right - line.left - 25.95).abs() < 0.1, "{}", line.right - line.left);
    assert!((line.ascent + line.descent - 12.19).abs() < 0.1, "{}", line.ascent + line.descent);
}
