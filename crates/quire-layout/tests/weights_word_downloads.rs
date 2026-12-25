//! Word downloads each weight and width of a font family as a font of its own, with its own letter
//! widths and line height, and slants or emboldens those that have no such face (measured in Word).
use std::sync::Arc;

use quire_layout::{Engine, Item};
use quire_model::*;

/// The width of `text` at 100 points, and its line's height.
fn size(font: &str, text: &str, bold: bool, italic: bool) -> (f32, f32) {
    let run = CharProps { fonts: Fonts::all(font), size: Some(200), bold: Some(bold), italic: Some(italic), ..Default::default() };
    let mut p = Paragraph::new(text, Arc::new(run));
    p.props.line = Some(LineSpacing::Multiple(1.0));
    // (An alternative the font table names is for a font Word can't get.)
    let font_alts = Arc::new([(font.into(), "Courier New".into())].into_iter().collect());
    let l = Engine::new().layout(&Document { body: vec![Block::para(p)], font_alts, ..Default::default() });
    let line = l.pages[0].items.iter().find_map(|i| if let Item::Para(p) = i { Some(p.layout.lines[0].clone()) } else { None }).unwrap();
    (line.right - line.left, line.height)
}

#[test]
fn weights_have_their_own_metrics() {
    // (In 2048ths, from the fonts in Word's PDF.)
    let em = 100.0 / 2048.0;
    for (font, bold, italic, width, height) in [
        ("Montserrat Medium", false, false, 1225 + 1395, 1982 + 514),
        ("Montserrat Medium", true, false, 1225 + 1395, 1982 + 514),
        ("Montserrat Medium", false, true, 1397 + 1395, 1982 + 514),
        ("Montserrat Medium", true, true, 1397 + 1395, 1982 + 514),
        ("Poppins Medium", false, true, 1389 + 1329, 2355 + 717),
        ("Barlow Condensed SemiBold", false, false, 889 + 899, 2048 + 410),
        ("Roboto Condensed", true, false, 965 + 1008, 1946 + 512),
        ("Arial Nova Cond", true, true, 993 + 1049, 2011 + 466),
    ] {
        let (w, h) = size(font, "an", bold, italic);
        let (width, height) = (width as f32 * em, height as f32 * em);
        assert!((w - width).abs() < 0.3 && (h - height).abs() < 0.3, "{font} {bold} {italic}: {w} {h}, not {width} {height}");
    }
}
