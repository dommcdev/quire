//! Word doesn't have Noto Sans Symbols, which Google Docs sets bullets in: the font table tells what it uses
//! instead, also where this computer has the font. Measured in Word by the widths of a letter at 10pt.
use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

fn width(font: &str, roman: bool, alt: Option<&str>) -> f32 {
    let fonts = Fonts::all(font);
    let p = Paragraph::new("xxxxxxxxxx", Arc::new(CharProps { fonts, size: Some(20), ..Default::default() }));
    let d = Document {
        body: vec![Block::para(p)],
        listed_fonts: Arc::new(vec![ListedFont { name: font.into(), roman, charset: 0 }]),
        font_alts: Arc::new(alt.map(|a| (font.into(), a.into())).into_iter().collect()),
        ..Default::default()
    };
    let l = Engine::new().layout(&d);
    l.pages[0].items.iter().find_map(|i| if let Item::Para(p) = i { Some(p.layout.shaped.clusters.iter().map(|c| c.adv).sum::<f32>() / 10.0) } else { None }).unwrap()
}

#[test]
fn the_font_table_tells_what_word_uses_for_noto_symbols() {
    for font in ["Noto Sans Symbols", "Noto Sans Symbols 2", "Noto Sans Mono", "Noto Color Emoji", "Noto Emoji"] {
        for (roman, alt, word) in [
            (false, Some("Calibri"), 4.33),
            (false, Some("Times New Roman"), 5.0),
            (false, None, 4.33),
            (false, Some("Zzq Gone"), 4.33),
            (true, None, 4.88),
        ] {
            let w = width(font, roman, alt);
            assert!((w - word).abs() < 0.1, "{font} {roman} {alt:?}: {w}, Word {word}");
        }
    }
}
