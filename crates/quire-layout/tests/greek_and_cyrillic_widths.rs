//! Greek and Cyrillic text in Cambria, Consolas and Tahoma has those fonts' own widths, whatever
//! stands in for them (from the fonts Word puts in its PDFs).
use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

#[test]
fn greek_and_cyrillic_letters_have_the_widths_of_the_font() {
    for (font, c, width) in [("Cambria", "А", 1276), ("Cambria", "Ω", 1391), ("Consolas", "А", 1126), ("Tahoma", "А", 1228), ("Tahoma", "Ω", 1438)] {
        let props = Arc::new(CharProps { fonts: Fonts::all(font), size: Some(40), ..Default::default() });
        let d = Document { body: vec![Block::para(Paragraph::new(&c.repeat(10), props))], ..Default::default() };
        let l = Engine::new().layout(&d);
        let w: f32 = l.pages[0].items.iter().find_map(|i| if let Item::Para(p) = i { Some(p.layout.frags.iter().map(|f| f.w).sum()) } else { None }).unwrap();
        let word = 200.0 * width as f32 / 2048.0;
        assert!((w - word).abs() < 0.1, "{font} {c}: {w} not {word}");
    }
}
