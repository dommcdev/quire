//! A list label sizes its line by the font Word draws it in, not the one it names. Measured in Word with 30pt
//! labels: signs from Segoe UI Symbol make a line 4.5pt higher than Times New Roman's bullets, whatever the
//! label's font.
use std::sync::Arc;

use quire_layout::*;
use quire_model::numbering::{AbstractNum, Level, Num, NumFormat};
use quire_model::*;

/// The height of the line of a 30pt label.
fn height(font: &str, text: &str) -> f32 {
    let mut level = Level::new(0, NumFormat::Bullet, text, 720, 720);
    level.chars = CharProps { fonts: Fonts::all(font), size: Some(60), ..Default::default() };
    let mut d = Document::default();
    let numbering = Arc::make_mut(&mut d.numbering);
    numbering.abstracts.push(AbstractNum { id: 0, levels: vec![level], multi_level_type: None, style_link: None, num_style_link: None, source_xml: None });
    numbering.nums.push(Num { id: 1, abstract_id: 0, overrides: Vec::new() });
    let mut p = Paragraph::new("Text", Arc::default());
    p.props.numbering = Some(Some(NumRef { num_id: 1, level: 0 }));
    d.body = vec![Block::para(p)];
    let l = Engine::new().layout(&d);
    l.pages[0].items.iter().find_map(|i| if let Item::Para(p) = i { Some(p.layout.lines[0].height) } else { None }).unwrap()
}

#[test]
fn labels_are_as_high_as_the_font_that_draws_them() {
    let times = height("Times New Roman", "●");
    for font in ["Times New Roman", "Arial", "Calibri", "Georgia", "Verdana"] {
        for sign in ["➢", "✓"] {
            let h = height(font, sign);
            assert!((h - times - 4.5).abs() < 0.3, "{font} {sign}: {h}, Times New Roman's bullet {times}");
        }
    }
}
