//! Glyphs of symbol fonts in the text are drawn by stand-ins stretched to be where Word has the
//! real ones, whose widths they take. Measured in Word.
use std::sync::Arc;

use quire_layout::{Engine, Item};
use quire_model::*;

/// Of `text` at 48 points: each fragment's place, width, and how much its style is raised.
fn frags(font: &str, text: &str, prepare: fn(&mut CharProps)) -> Vec<(f32, f32, f32, bool)> {
    let mut d = Document::default();
    let mut props = CharProps { fonts: Fonts::all(font), size: Some(96), ..Default::default() };
    prepare(&mut props);
    d.body = vec![Block::para(Paragraph::new(text, Arc::new(props)))];
    let l = Engine::new().layout(&d);
    let Item::Para(p) = l.pages[0].items.iter().find(|i| matches!(i, Item::Para(_))).unwrap() else { unreachable!() };
    p.layout.frags.iter().map(|f| {
        let st = &p.layout.shaped.styles[f.style as usize];
        (f.x, f.w, st.shift, st.fitted.is_some())
    }).collect()
}

#[test]
fn each_glyph_is_fitted_on_its_own() {
    // Two arrows of Wingdings (F0E7), 1.067em wide.
    let f = frags("Wingdings", "🡸🡸", |_| {});
    assert_eq!(f.len(), 2);
    assert!(f.iter().all(|f| f.3 && (f.1 - 51.2).abs() < 0.3), "{f:?}");
    assert!((f[1].0 - f[0].0 - 51.2).abs() < 0.3, "{f:?}");
}

#[test]
fn other_text_and_underlined_glyphs_are_not() {
    assert!(frags("Arial", "αβ", |_| {}).iter().all(|f| !f.3));
    assert!(frags("Symbol", "αβ", |c| c.underline = Some(Underline::Single)).iter().all(|f| !f.3));
    assert!(frags("Symbol", "αβ", |_| {}).iter().all(|f| f.3));
}
