//! Fonts with only an old `kern` table are kerned where ligatures are off, and not where they're on.
//! Measured in Word: "AVA" at 40 points.
use std::sync::Arc;

use quire_layout::{Engine, Item};
use quire_model::*;

#[test]
fn ligatures_turn_an_old_kern_table_off() {
    for (font, kerned, plain) in [("Tahoma", 22.9, 23.98), ("Garamond", 22.62, 27.05), ("Century", 24.5, 28.85), ("Arial Narrow", 19.46, 21.86), ("Microsoft YaHei", 25.73, 28.13)] {
        for (ligatures, word) in [(false, kerned), (true, plain)] {
            let props = CharProps { fonts: Fonts::all(font), size: Some(80), kern: Some(2), ligatures: Some(ligatures), ..Default::default() };
            let mut d = Document::default();
            d.body = vec![Block::para(Paragraph::new("AVA", Arc::new(props)))];
            let l = Engine::new().layout(&d);
            let Item::Para(p) = l.pages[0].items.iter().find(|i| matches!(i, Item::Para(_))).unwrap() else { unreachable!() };
            assert!((p.layout.advs[0] - word).abs() < 0.12, "{font} {ligatures}: {} {word}", p.layout.advs[0]);
        }
    }
}

#[test]
fn disabling_opentype_selects_the_legacy_pairs_and_advances() {
    // Word's compatibility switch leaves w:kern active. With the switch off, Aptos loses
    // the GPOS-only ll pair, and Calibri rounds the legacy adjustment for rs separately.
    for (font, text, size, glyph, legacy, modern) in [
        ("Aptos", "Hello", 24, 2, 26, 25),
        ("Calibri", "First line", 22, 2, 30, 31),
    ] {
        let props = Arc::new(CharProps { fonts: Fonts::all(font), size: Some(size), kern: Some(2), ..Default::default() });
        for (disabled, expected) in [(true, legacy), (false, modern)] {
            let mut doc = Document::default();
            Arc::make_mut(&mut doc.settings).no_ligatures = disabled;
            doc.body = vec![Block::para(Paragraph::new(text, props.clone()))];
            let layout = Engine::new().layout(&doc);
            let para = layout.pages[0].items.iter().find_map(|item| if let Item::Para(p) = item { Some(p) } else { None }).unwrap();
            assert_eq!(para.layout.printed(0).glyphs[glyph].advance, expected, "{font}, OpenType disabled: {disabled}");
        }
    }
}

#[test]
fn a_replaced_font_is_shaped_only_with_ligatures() {
    // The I of "Item" at 12 points, Word's numbers. Helvetica and Times count as installed.
    for (font, plain, joined) in [("Times New Roman", 33, 33), ("Times", 33, 33), ("Liberation Serif", 32, 33), ("Thorndale", 32, 33)] {
        for (ligatures, expected) in [(false, plain), (true, joined)] {
            let props = CharProps { fonts: Fonts::all(font), size: Some(24), kern: Some(2), ligatures: Some(ligatures), ..Default::default() };
            let mut doc = Document::default();
            doc.body = vec![Block::para(Paragraph::new("Item", Arc::new(props)))];
            let layout = Engine::new().layout(&doc);
            let para = layout.pages[0].items.iter().find_map(|item| if let Item::Para(p) = item { Some(p) } else { None }).unwrap();
            assert_eq!(para.layout.printed(0).glyphs[0].advance, expected, "{font}, ligatures: {ligatures}");
        }
    }
}

#[test]
fn a_ligature_is_kerned_as_one_glyph() {
    // Word's advance for the ff of "buffet" in Aptos 12: the pair of f and e would make it 59.
    let props = CharProps { fonts: Fonts::all("Aptos"), size: Some(24), kern: Some(2), ligatures: Some(true), ..Default::default() };
    let mut doc = Document::default();
    doc.body = vec![Block::para(Paragraph::new("buffet", Arc::new(props)))];
    let layout = Engine::new().layout(&doc);
    let para = layout.pages[0].items.iter().find_map(|item| if let Item::Para(p) = item { Some(p) } else { None }).unwrap();
    let line = para.layout.printed(0);
    assert_eq!(line.edges[4][0] - line.edges[2][0], 60);
}
