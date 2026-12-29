//! A letter's width in Word's font by itself, whatever is kerned, joined or installed (from the font files).
use std::sync::Arc;

use quire_layout::{Engine, Item};
use quire_model::*;

#[test]
fn a_letter_has_the_width_of_words_font() {
    for (font, text, widths) in [("Times New Roman", "A A", [1479, 512, 1479]), ("Arial Narrow", "of ", [934, 467, 467]), ("Calibri", "ti ", [686, 470, 463])] {
        let props = CharProps { fonts: Fonts::all(font), size: Some(24), kern: Some(2), ligatures: Some(true), ..Default::default() };
        let mut d = Document::default();
        Arc::make_mut(&mut d.settings).no_ligatures = false;
        d.body = vec![Block::para(Paragraph::new(text, Arc::new(props)))];
        let l = Engine::new().layout(&d);
        let Item::Para(p) = l.pages[0].items.iter().find(|i| matches!(i, Item::Para(_))).unwrap() else { unreachable!() };
        let st = &p.layout.shaped.styles[p.layout.shaped.clusters[0].style as usize];
        assert_eq!([0, 1, 2].map(|i| st.own_width(text, i..i + 1).unwrap()), widths, "{font}");
        assert!(st.font_name().eq_ignore_ascii_case(font));
    }
}
