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
