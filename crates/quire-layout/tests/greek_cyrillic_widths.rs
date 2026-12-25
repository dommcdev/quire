//! Greek, Cyrillic and Vietnamese letters are as wide as in the font Word has, not as in its stand-in,
//! and so are the letters of each of its faces. Measured in Word (modes 11, 14 and 15, also in a table).
use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

/// The width of `text` at 100 points.
fn width(font: &str, text: &str, bold: bool, italic: bool) -> f32 {
    let run = CharProps { fonts: Fonts::all(font), size: Some(200), bold: Some(bold), italic: Some(italic), ..Default::default() };
    let l = Engine::new().layout(&Document { body: vec![Block::para(Paragraph::new(text, Arc::new(run)))], ..Default::default() });
    let line = l.pages[0].items.iter().find_map(|i| if let Item::Para(p) = i { Some(p.layout.lines[0].clone()) } else { None }).unwrap();
    line.right - line.left
}

#[test]
fn letters_beyond_latin_are_as_wide_as_in_words_font() {
    for (font, text, bold, italic, word) in [
        ("Roboto", "Жд", false, false, 151.2),
        ("Roboto", "Жд", true, false, 163.1),
        ("Aptos", "Жд", true, false, 157.4),
        ("Open Sans", "λΩ", false, true, 121.6),
        ("Verdana Pro", "Жд", false, false, 159.5),
        ("Montserrat", "ưọ", false, false, 130.6),
        ("Fira Sans", "Hx", true, false, 117.8),
        ("Merriweather", "Hx", false, true, 126.4),
        ("Daytona", "Hx", false, true, 122.9),
    ] {
        let w = width(font, text, bold, italic);
        assert!((w - word).abs() < 0.3, "{font} {text} {bold} {italic}: {w}");
    }
}
