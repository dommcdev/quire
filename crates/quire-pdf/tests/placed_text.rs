use std::sync::Arc;

use krilla::page::PageSettings;
use krilla::text::Font;
use krilla::{Document, SerializeSettings};
use quire_pdf::placed::{PlacedGlyph, Run, draw};
use quire_place::pdf::Page;

const FONT: &[u8] = include_bytes!("../../../assets/fonts/Caladea-Regular.ttf");

/// One page with these advances (in dots) for glyphs 3, 4, 5…, all 500 wide in `/Widths`.
fn page(advances: &[i32]) -> String {
    let font = Font::new_with_widths(FONT.to_vec().into(), 0, Arc::from([500u16; 40])).unwrap();
    let settings = SerializeSettings { compress_content_streams: false, ..Default::default() };
    let mut document = Document::new_with(settings);
    let mut sheet = document.start_page_with(PageSettings::from_wh(612.0, 792.0).unwrap().with_rgb_group(true));
    let mut surface = sheet.surface();
    let glyphs: Vec<_> = (0..).zip(advances).map(|(i, &advance)| PlacedGlyph { id: i as u32 + 3, text: i..i + 1, advance, width: 500 }).collect();
    let run = Run { font: &font, em: 100, scale: 1.0, at: (600, 686), text: &"abcdefgh"[..advances.len()], glyphs: &glyphs, skew: 0.0, embolden: false, effects: false, paint: Default::default() };
    draw(&mut surface, &Page::new(12240.0, 15840.0), 792.0, &run);
    surface.finish();
    sheet.finish();
    String::from_utf8_lossy(&document.finish().unwrap()).into_owned()
}

#[test]
fn writes_whole_adjustments_at_plain_positions() {
    let pdf = page(&[50, 52, 49, 50]);
    // 12 pt, 1 inch from the left; 2 dots wider and 1 narrower are 20 and 10
    // thousandths, and Word cuts halves off towards zero.
    assert!(pdf.contains(" 12 Tf 1 0 0 1 72.024 709.66 Tm"), "{pdf}");
    assert!(pdf.contains(")-19("), "{pdf}");
    assert!(pdf.contains(")10("), "{pdf}");
    assert!(!pdf.contains(" cm") && !pdf.contains(" Tc"), "{pdf}");
    assert!(pdf.contains("/CS/DeviceRGB"), "{pdf}");
}

#[test]
fn writes_even_spacing_once() {
    let pdf = page(&[51; 8]);
    assert!(pdf.contains("0.12 Tc"), "{pdf}");
    assert!(pdf.contains("0 Tc"), "{pdf}");
    assert!(!pdf.contains(")-10("), "{pdf}");
}

#[test]
fn replaced_widths_are_whole_numbers() {
    let pdf = page(&[50]);
    let widths = pdf.split("/W [").nth(1).or_else(|| pdf.split("/W[").nth(1)).unwrap();
    assert!(widths.split(']').next().unwrap().split_whitespace().all(|n| n.parse::<u16>().is_ok()), "{pdf}");
}
