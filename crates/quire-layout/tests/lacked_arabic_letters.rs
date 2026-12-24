//! Word's Arial and Times New Roman have the letters of Pashto and Urdu, which older ones installed
//! here may lack: lines with them are as high as others, and they're as wide as Word's (measured in
//! Word). Where neither font is installed there's nothing to tell.
use quire_layout::{Engine, FontSystem, Item};
use quire_model::*;
use std::sync::Arc;

#[test]
fn letters_an_older_arial_lacks_are_like_the_others() {
    if !FontSystem::new().is_installed("Arial") {
        return;
    }
    let mut eng = Engine::new();
    let mut line = |text: &str| {
        let run = CharProps { fonts: Fonts::all("Arial"), size: Some(40), rtl: Some(true), ..Default::default() };
        let l = eng.layout(&Document { body: vec![Block::para(Paragraph::new(text, Arc::new(run)))], ..Default::default() });
        l.pages[0].items.iter().find_map(|i| if let Item::Para(p) = i { Some((p.layout.lines[0].height, p.layout.lines[0].right - p.layout.lines[0].left)) } else { None }).unwrap()
    };
    let (height, _) = line("ب");
    // Reh with ring, heh goal alone and yeh barree after a letter that joins it, in 2048ths of an em.
    for (text, joined) in [("\u{693}", ""), ("\u{6c1}", ""), ("\u{6d2}", "ل")] {
        let (h, w) = line(&format!("{joined}{text}"));
        assert!((h - height).abs() < 0.01, "{text}: {h} {height}");
        let want = match text { "\u{693}" => 1001.0, "\u{6c1}" => 578.0, _ => 1663.0 + 424.0 } / 2048.0 * 20.0;
        assert!((w - want).abs() < 0.1, "{text}: {w} {want}");
    }
}
