//! What stands in for a symbol font's bullet is as large as the font's own glyph and where it is,
//! which Word shows: its dot at 16pt is 5.7pt wide with its centre 4.5pt above the baseline.
use std::sync::Arc;

use quire_layout::*;
use quire_model::numbering::{AbstractNum, Level, Num, NumFormat};
use quire_model::*;

/// Where a 16pt bullet's ink is: left, top, right and bottom from its place on the baseline (y down).
fn ink(font: &str, raw: &str) -> [f32; 4] {
    let mut level = Level::new(0, NumFormat::Bullet, &symbols::bullet_text(Some(font), raw), 720, 360);
    level.chars.fonts = Fonts::all("Arial");
    level.symbol = Some((font.into(), raw.into()));
    let mut d = Document::default();
    let numbering = Arc::make_mut(&mut d.numbering);
    numbering.abstracts.push(AbstractNum { id: 0, levels: vec![level], multi_level_type: None, style_link: None, num_style_link: None, source_xml: None });
    numbering.nums.push(Num { id: 1, abstract_id: 0, overrides: Vec::new() });
    let mut p = Paragraph::new("Text", Arc::default());
    p.props.numbering = Some(Some(NumRef { num_id: 1, level: 0 }));
    p.mark = Arc::new(CharProps { size: Some(32), ..Default::default() });
    d.body = vec![Block::para(p)];
    let mut eng = Engine::new();
    let l = eng.layout(&d);
    let Item::Para(pp) = &l.pages[0].items[0] else { panic!("expected a paragraph") };
    let label = &pp.layout.label.as_ref().unwrap().0;
    let points = eng.shaper.glyph_runs(&label.text, &label.style).into_iter().flat_map(|r| r.outlines().unwrap()).flatten().flatten();
    let points = points.map(|[x, y]| [x * label.style.scale_x + label.dx, y - label.style.shift]);
    points.fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |b, p| [b[0].min(p[0]), b[1].min(p[1]), b[2].max(p[0]), b[3].max(p[1])])
}

#[test]
fn bullets_fill_the_symbol_fonts_ink() {
    for (font, raw, word) in [("Symbol", "\u{F0B7}", [0.84, -7.36, 6.51, -1.65]), ("Wingdings", "\u{F0A7}", [1.36, -8.08, 6.0, -3.44])] {
        let b = ink(font, raw);
        assert!(b.iter().zip(word).all(|(a, w)| (a - w).abs() < 0.2), "{font}: {b:?}, Word {word:?}");
    }
}
