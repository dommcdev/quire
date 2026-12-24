//! Monotype Corsiva, for all its name, isn't monospaced: it is drawn with the letters of Zapf
//! Chancery, or with other proportional ones.
use std::sync::Arc;

use quire_layout::Engine;
use quire_model::*;

/// The font the text of a document set in `font` is drawn in.
fn drawn_in(font: &str) -> &'static str {
    let p = Paragraph::new("Brunch", Arc::new(CharProps { fonts: Fonts::all(font), ..Default::default() }));
    let doc = Document { body: vec![Block::para(p)], ..Default::default() };
    let out = Engine::new().layout(&doc);
    let quire_layout::Item::Para(p) = &out.pages[0].items[0] else { panic!("no text") };
    p.layout.shaped.styles[0].family
}

#[test]
fn monotype_corsiva_is_not_monospaced() {
    assert_ne!(drawn_in("Monotype Corsiva"), drawn_in("Aptos Mono"));
}
