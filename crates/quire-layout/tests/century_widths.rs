//! Text in Century has its own widths and line height whatever font stands in for it, and bold and
//! italic text the regular ones, as Word has no other faces of it. Measured in Word.
use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

/// The width and line height of `text` at 20 points.
fn measure(font: &str, bold: bool, italic: bool, text: &str) -> (f32, f32) {
    let props = CharProps { fonts: Fonts::all(font), size: Some(40), bold: Some(bold), italic: Some(italic), ..Default::default() };
    let mut d = Document::default();
    let mut p = Paragraph::new(text, Arc::new(props));
    p.props.line = Some(LineSpacing::Multiple(1.0));
    d.body = vec![Block::para(p)];
    let l = Engine::new().layout(&d);
    l.pages[0].items.iter().find_map(|i| match i {
        Item::Para(p) => Some((p.layout.lines[0].right - p.layout.lines[0].left, p.layout.lines[0].height)),
        _ => None,
    }).unwrap()
}

#[test]
fn century_has_its_own_widths_in_every_face() {
    // T, e, s, t, e, r, s and Z in 2048ths of an em.
    let want = (1366 + 1024 + 948 + 797 + 1024 + 909 + 948 + 1251) as f32 / 2048.0 * 20.0;
    for (bold, italic) in [(false, false), (true, false), (false, true), (true, true)] {
        let (w, h) = measure("Century", bold, italic, "TestersZ");
        assert!((w - want).abs() < 0.1, "{bold} {italic}: {w} {want}");
        assert!((h - 24.05).abs() < 0.1, "{h}");
    }
    let (w, _) = measure("Century Schoolbook", false, false, "TestersZ");
    assert!((w - want).abs() < 0.1, "{w} {want}");
}
