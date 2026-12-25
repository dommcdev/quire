//! Latin Office cloud fonts retain their Word metrics even when the document lists a local alternative.
use std::sync::Arc;

use quire_layout::{Engine, Item};
use quire_model::*;

/// Width and line height of `an` at 100 points.
fn size(engine: &mut Engine, font: &str, bold: bool, italic: bool) -> (f32, f32) {
    let run = CharProps { fonts: Fonts::all(font), size: Some(200), bold: Some(bold), italic: Some(italic), ..Default::default() };
    let mut p = Paragraph::new("an", Arc::new(run));
    p.props.line = Some(LineSpacing::Multiple(1.0));
    // (An alternative the font table names is for a font Word can't get.)
    let font_alts = Arc::new([(font.into(), "Courier New".into())].into_iter().collect());
    let l = engine.layout(&Document { body: vec![Block::para(p)], font_alts, ..Default::default() });
    let line = l.pages[0].items.iter().find_map(|i| if let Item::Para(p) = i { Some(p.layout.lines[0].clone()) } else { None }).unwrap();
    (line.right - line.left, line.height)
}

#[test]
fn cloud_fonts_use_word_widths_and_line_heights() {
    // (In 2048ths, from the fonts in Word's PDF.)
    let mut engine = Engine::new();
    let em = 100.0 / 2048.0;
    for (font, bold, italic, width, height) in [
        ("DM Sans", false, false, 1108 + 1171, 2032 + 635),
        ("Lora", true, false, 1073 + 1303, 2060 + 561),
        ("Lora", false, true, 1122 + 1260, 2116 + 561),
        ("Josefin Sans", false, true, 1202 + 1133, 1536 + 512),
        ("Libre Franklin Light", true, true, 1114 + 1190, 1978 + 504),
        ("IBM Plex Mono Medium", false, false, 1229 + 1229, 2099 + 563),
        ("Inconsolata Condensed", false, false, 819 + 819, 1759 + 389),
        ("Inconsolata Expanded", false, false, 1229 + 1229, 1759 + 389),
        ("Titillium Web", false, false, 1026 + 1100, 2320 + 795),
        ("Hind", true, false, 1057 + 1188, 2161 + 1118),
        ("Heebo", false, false, 1114 + 1130, 2146 + 862),
        ("Trade Gothic Next", false, false, 1061 + 1128, 1964 + 493),
        ("Sagona", false, false, 1165 + 1339, 1966 + 485),
        ("Walbaum Display", false, false, 1034 + 1188, 2103 + 627),
        ("Segoe Sans Display", false, false, 1014 + 1139, 2242 + 482),
    ] {
        let (w, h) = size(&mut engine, font, bold, italic);
        let (width, height) = (width as f32 * em, height as f32 * em);
        assert!((w - width).abs() < 0.3 && (h - height).abs() < 0.3, "{font} {bold} {italic}: {w} {h}, not {width} {height}");
    }
}
