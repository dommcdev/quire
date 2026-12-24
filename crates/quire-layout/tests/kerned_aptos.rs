//! Aptos and Aptos Display, which new documents are in: each face has its own widths, and pairs of
//! letters are kerned where `w:kern` says so. Measured in Word at 10 points.
use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

fn width(font: &str, text: &str, bold: bool, kern: Option<u16>) -> f32 {
    let run = CharProps { fonts: Fonts::all(font), size: Some(20), bold: Some(bold), kern, ..Default::default() };
    let l = Engine::new().layout(&Document { body: vec![Block::para(Paragraph::new(text, Arc::new(run)))], ..Default::default() });
    let line = l.pages[0].items.iter().find_map(|i| if let Item::Para(p) = i { Some(p.layout.lines[0].clone()) } else { None }).unwrap();
    line.right - line.left
}

#[test]
fn aptos_is_kerned_and_has_a_bold_face() {
    // (Word: 41.94, 58.1 and 69.5 kerned.)
    for (text, bold, plain, kerned) in [("Lieferzeit", true, 42.42, 41.94), ("Bezeichnung", true, 58.45, 58.1), ("Komponente(n):", false, 69.87, 69.5)] {
        let (a, b) = (width("Aptos", text, bold, None), width("Aptos", text, bold, Some(2)));
        assert!((a - plain).abs() < 0.05, "{text}: {a}");
        assert!((b - kerned).abs() < 0.15, "{text} kerned: {b}");
    }
}
