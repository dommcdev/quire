//! Emoji are one letter of Segoe UI Emoji, whatever they're made of. Measured in Word.
use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

/// The width of `runs` (text, font), in ems, and the height of their line, at 20pt.
fn size(runs: &[(&str, &str)]) -> (f32, f32) {
    let mut p = Paragraph::new("", Arc::default());
    for (text, font) in runs {
        p.insert_str(p.len(), text, &Arc::new(CharProps { fonts: Fonts::all(font), size: Some(40), ..Default::default() }));
    }
    p.props = ParaProps { line: Some(LineSpacing::Multiple(1.0)), space_before: Some(0), space_after: Some(0), ..Default::default() };
    let l = Engine::new().layout(&Document { body: vec![Block::para(p)], ..Default::default() });
    let Item::Para(p) = &l.pages[0].items[0] else { panic!() };
    let line = &p.layout.lines[0];
    ((line.right - line.left) / 20.0, line.ascent + line.descent)
}

#[test]
fn emoji_are_as_wide_as_segoe_ui_emojis() {
    for font in ["Arial", "Times New Roman", "Segoe UI Emoji"] {
        for (text, em) in [("1\u{fe0f}\u{20e3}", 1.37), ("#\u{fe0f}\u{20e3}", 1.37), ("✔\u{fe0f}", 1.37), ("☎\u{fe0f}", 1.37), ("✅", 1.37), ("😀", 1.37), ("👍🏽", 1.37), ("🇳🇱", 0.96), ("😀📞", 2.75)] {
            let (w, h) = size(&[(text, font)]);
            assert!((w - em).abs() < 0.01 && (h - 26.6).abs() < 0.1, "{text:?} in {font}: {w} {h}");
        }
    }
    // Over two runs, too.
    let (w, h) = size(&[("1\u{fe0f}", "Arial"), ("\u{20e3}", "Segoe UI Symbol")]);
    assert!((w - 1.37).abs() < 0.01 && (h - 26.6).abs() < 0.1, "{w} {h}");
}

#[test]
fn other_symbols_and_numbers_are_not_emoji() {
    for (text, em) in [("☎", 1.01), ("1\u{fe0f}", 0.556), ("12", 1.112)] {
        let (w, _) = size(&[(text, "Arial")]);
        assert!((w - em).abs() < 0.01, "{text:?}: {w}");
    }
    assert!((size(&[("🕽", "Wingdings 2")]).0 - 1.37).abs() > 0.1);
}
