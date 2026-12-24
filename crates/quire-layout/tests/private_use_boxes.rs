//! A private-use character in an ordinary font is the font's box for letters it lacks, as wide as
//! that and never another font's letter for the code (measured in Word).
use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

#[test]
fn private_use_characters_are_boxes_of_their_font() {
    for (font, adv, left) in [("Times New Roman", 0.7778, 0.1387), ("Arial", 0.75, 0.125)] {
        for c in ["\u{F06F}", "\u{E000}", "\u{F8FF}", "\u{F001}"] {
            let props = Arc::new(CharProps { fonts: Fonts::all(font), size: Some(40), ..Default::default() });
            let d = Document { body: vec![Block::para(Paragraph::new(&format!("n{c}n"), props))], ..Default::default() };
            let l = Engine::new().layout(&d);
            let p = l.pages[0].items.iter().find_map(|i| if let Item::Para(p) = i { Some(p.layout.clone()) } else { None }).unwrap();
            let at = |i: usize| p.frags.iter().find(|f| f.bytes.start as usize <= i && i < f.bytes.end as usize).unwrap();
            let (b, after) = (at(1), at(4));
            let start = b.x;
            // Its outline's middle starts half a line in.
            let n = p.frags[0].w;
            assert!((after.x - n - adv * 20.0).abs() < 0.05, "{font} {c:?}: {} wide", after.x - n);
            let st = &p.shaped.styles[b.style as usize];
            assert!(st.fx.stroke.as_ref().is_some_and(|s| (s.width - 0.0156 * 20.0).abs() < 0.01), "{font} {c:?}");
            assert!(start >= n - 1.0 && start < n + left * 20.0 + 1.0, "{font} {c:?}: at {start}");
        }
    }
}
