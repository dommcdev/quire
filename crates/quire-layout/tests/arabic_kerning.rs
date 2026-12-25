//! Word's own Arabic fonts kern letters that don't join, whatever `w:kern` is, and have their own
//! widths of lam and alef (measured in Word at 40pt).
use std::sync::Arc;

use quire_layout::{Engine, FontSystem, Item, ParaLayout};
use quire_model::*;

fn layout(text: &str, font: &str, bold: bool) -> Arc<ParaLayout> {
    let mut p = Paragraph::new(text, Arc::new(CharProps { fonts: Fonts::all(font), size: Some(80), cs_size: Some(80), bold: Some(bold), cs_bold: Some(bold), rtl: Some(true), ..Default::default() }));
    p.props.bidi = Some(true);
    let doc = Document { body: vec![Block::para(p)], ..Default::default() };
    let out = Engine::new().layout(&doc);
    out.pages[0].items.iter().find_map(|i| if let Item::Para(p) = i { Some(p.layout.clone()) } else { None }).unwrap()
}

/// The width of `text` less those of `parts` on their own, in 2048ths of an em.
fn kern(text: &str, parts: &[&str], font: &str, bold: bool) -> f32 {
    let width = |t: &str| layout(t, font, bold).advs.iter().sum::<f32>();
    (width(text) - parts.iter().map(|p| width(p)).sum::<f32>()) / 40.0 * 2048.0
}

#[test]
fn letters_that_dont_join_are_kerned() {
    let mut fonts = FontSystem::new();
    if !["Arial", "Noto Sans Arabic"].iter().any(|f| fonts.is_installed(f)) {
        eprintln!("skipped: no font for Arabic is installed");
        return;
    }
    let (simplified, traditional, sakkal) = ("Simplified Arabic", "Traditional Arabic", "Sakkal Majalla");
    for (text, parts, font, bold, amount) in [
        ("را", &["ر", "ا"][..], simplified, false, -504.0),
        ("را", &["ر", "ا"], simplified, true, -470.0),
        ("ره", &["ر", "ه"], simplified, false, -1186.0),
        // Marks don't matter, nor what joins the first letter from before but for alef.
        ("وَا", &["و", "ا"], simplified, false, -303.0),
        ("اع", &["ا", "ع"], simplified, false, -303.0),
        ("باع", &["با", "ع"], simplified, false, 0.0),
        ("وه", &["و", "ه"], traditional, false, -648.0),
        ("دا", &["د", "ا"], traditional, false, 0.0),
        // Lam and alef are one.
        ("رلا", &["ر", "لا"], simplified, false, -627.0),
        // The second of two such letters isn't kerned again in Sakkal Majalla, but is in the others.
        ("ررا", &["ر", "ر", "ا"], simplified, false, -192.0 - 504.0),
        ("ووا", &["و", "و", "ا"], sakkal, false, -148.0),
        // A space comes nearer too.
        ("ر ا", &["ر", " ", "ا"], sakkal, true, -260.0),
        ("ا ک", &["ا", " ", "ک"], traditional, false, -297.0),
        ("ر ا", &["ر", " ", "ا"], simplified, false, 0.0),
        // Others have none.
        ("را", &["ر", "ا"], "Arabic Transparent", false, 0.0),
    ] {
        let k = kern(text, parts, font, bold);
        assert!((k - amount).abs() < 12.0, "{text} in {font}, bold {bold}: {k}, in Word {amount}");
    }
    // Lam and alef joined to the letter before.
    let width = layout("بلا", traditional, false).advs.iter().sum::<f32>() / 40.0 * 2048.0;
    assert!((width - 1444.0).abs() < 12.0, "{width}");
}
