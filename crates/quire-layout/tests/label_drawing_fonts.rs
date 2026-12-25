//! A list label sizes its line by the font Word draws it in, not the one it names. Measured in Word with 30pt
//! labels: signs from Segoe UI Symbol make a line 4.5pt higher than Times New Roman's bullets, whatever the
//! label's font, and an embedded font without a shape gives way to Times New Roman, in text too.
use std::sync::Arc;

use quire_layout::*;
use quire_model::numbering::{AbstractNum, Level, Num, NumFormat};
use quire_model::*;

/// The label's width and its line's height, then the width of the same sign as text.
fn label(font: &str, embedded: bool, text: &str) -> (f32, f32, f32) {
    let chars = CharProps { fonts: Fonts::all(font), size: Some(60), ..Default::default() };
    let mut level = Level::new(0, NumFormat::Bullet, text, 720, 720);
    level.chars = chars.clone();
    let mut d = Document::default();
    if embedded {
        d.embedded_fonts = Arc::new(vec![EmbeddedFont { family: font.into(), data: Arc::from(quire_layout::fonts::BUNDLED[0]) }]);
    }
    let numbering = Arc::make_mut(&mut d.numbering);
    numbering.abstracts.push(AbstractNum { id: 0, levels: vec![level], multi_level_type: None, style_link: None, num_style_link: None, source_xml: None });
    numbering.nums.push(Num { id: 1, abstract_id: 0, overrides: Vec::new() });
    let mut p = Paragraph::new("Text", Arc::default());
    p.props.numbering = Some(Some(NumRef { num_id: 1, level: 0 }));
    d.body = vec![Block::para(p), Block::para(Paragraph::new(text, Arc::new(chars)))];
    let l = Engine::new().layout(&d);
    let paras: Vec<_> = l.pages[0].items.iter().filter_map(|i| if let Item::Para(p) = i { Some(&p.layout) } else { None }).collect();
    let own = Engine::new().shaper.measure(text, &paras[0].label.as_ref().unwrap().0.style);
    (own, paras[0].lines[0].height, paras[1].shaped.clusters[0].adv)
}

#[test]
fn labels_are_as_high_as_the_font_that_draws_them() {
    let times = label("Times New Roman", false, "●").1;
    for font in ["Times New Roman", "Arial", "Calibri", "Georgia", "Verdana"] {
        for sign in ["➢", "✓"] {
            let h = label(font, false, sign).1;
            assert!((h - times - 4.5).abs() < 0.3, "{font} {sign}: {h}, Times New Roman's bullet {times}");
        }
    }
    // (The embedded font, Carlito, has neither shape.)
    for (shape, word) in [("■", 18.1), ("▲", 29.7)] {
        let (own, h, text) = label("Quiretf", true, shape);
        assert!((h - times).abs() < 0.2, "{shape}: {h}, Times New Roman's {times}");
        assert!((own - word).abs() < 0.2 && (text - word).abs() < 0.2, "{shape}: {own} and {text}, Word {word}");
    }
}
