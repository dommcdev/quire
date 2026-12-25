//! Constantia's own pairs of letters are kerned where `w:kern` says so, whatever the compatibility
//! mode and `enableOpenTypeFeatures`. Measured in Word.
use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

fn width(text: &str, half_points: u16, bold: bool, italic: bool, kern: Option<u16>) -> f32 {
    let run = CharProps { fonts: Fonts::all("Constantia"), size: Some(half_points), bold: Some(bold), italic: Some(italic), kern, ..Default::default() };
    let l = Engine::new().layout(&Document { body: vec![Block::para(Paragraph::new(text, Arc::new(run)))], ..Default::default() });
    let line = l.pages[0].items.iter().find_map(|i| if let Item::Para(p) = i { Some(p.layout.lines[0].clone()) } else { None }).unwrap();
    line.right - line.left
}

#[test]
fn constantia_is_kerned_with_its_own_pairs() {
    // How much narrower kerned text is in Word (points).
    for (text, size, bold, italic, word) in [
        ("ke ke P, Ts AV To Yo WA P. LT ka ry Te", 40, false, false, -23.28),
        ("HAVH", 72, false, false, -3.15),
        ("HAVH", 72, true, false, -3.29),
        ("HAVH", 72, false, true, -3.59),
        ("HP,H", 72, false, true, -4.36),
        // A space after "n" is kerned in upright letters only.
        ("Hn H", 72, false, false, -0.6),
        ("Hn H", 72, false, true, 0.0),
    ] {
        let by = width(text, size, bold, italic, Some(2)) - width(text, size, bold, italic, None);
        assert!((by - word).abs() < 0.25, "{text} bold {bold} italic {italic}: {by}, Word {word}");
    }
}
