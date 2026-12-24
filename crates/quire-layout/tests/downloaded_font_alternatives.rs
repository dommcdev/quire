//! Word downloads some fonts, and sets text in them whatever the font table has as an alternative
//! (measured in Word with PT Sans, Montserrat, Univers, Avenir Next LT Pro, Roboto Mono, EB Garamond,
//! Open Sans, Noto Sans, Lato, Poppins and Gisha).
use std::sync::Arc;

use quire_layout::{Engine, Item};
use quire_model::*;

fn width(font: &str, alt: Option<&str>) -> f32 {
    let props = Arc::new(CharProps { fonts: Fonts::all(font), size: Some(40), ..Default::default() });
    let d = Document {
        body: vec![Block::para(Paragraph::new("Hamburgefonstiv", props))],
        font_alts: Arc::new(alt.map(|a| (font.into(), a.into())).into_iter().collect()),
        ..Default::default()
    };
    let l = Engine::new().layout(&d);
    let Item::Para(p) = &l.pages[0].items[0] else { panic!() };
    p.layout.lines[0].right - p.layout.lines[0].left
}

#[test]
fn fonts_word_downloads_need_no_alternative() {
    for font in ["PT Sans", "Montserrat", "Avenir Next LT Pro"] {
        assert_eq!(width(font, Some("Courier New")), width(font, None), "{font}");
    }
    assert_eq!(width("Zzq Missing", Some("Courier New")), width("Courier New", None));
}
