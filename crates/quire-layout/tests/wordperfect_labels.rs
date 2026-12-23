//! With WordPerfect line heights (`suppressTopSpacingWP`) a list label makes its line higher only by
//! what's above it, never by its descent. Measured in Word.
use quire_layout::{Engine, Item};
use quire_model::numbering::*;
use quire_model::*;
use std::sync::Arc;

/// How far apart the lines of a list with this label are, in 12-point Times New Roman.
fn pitch(font: &str, size: u16, symbol: bool, compat: Option<u8>) -> f32 {
    let mut d = Document { numbering: Arc::default(), ..Default::default() };
    let s = Arc::make_mut(&mut d.settings);
    s.suppress_top_spacing_wp = true;
    (s.compat_mode, s.no_compat_mode) = (compat.unwrap_or(15), compat.is_none());
    let mut lv = Level::new(0, NumFormat::Bullet, "•", 720, 360);
    lv.chars = CharProps { fonts: Fonts::all(font), size: Some(size), ..Default::default() };
    lv.symbol = symbol.then(|| (font.into(), "\u{f0b7}".into()));
    let n = Arc::make_mut(&mut d.numbering);
    n.abstracts.push(AbstractNum { id: 0, levels: vec![lv], multi_level_type: None, style_link: None, num_style_link: None, source_xml: None });
    n.nums.push(Num { id: 1, abstract_id: 0, overrides: Vec::new() });
    let chars = Arc::new(CharProps { fonts: Fonts::all("Times New Roman"), size: Some(24), ..Default::default() });
    let line = |t: &str| {
        let mut p = Paragraph::new(t, chars.clone());
        p.mark = chars.clone();
        p.props.numbering = Some(Some(NumRef { num_id: 1, level: 0 }));
        (p.props.space_before, p.props.space_after, p.props.line) = (Some(0), Some(0), Some(LineSpacing::Multiple(1.0)));
        Block::para(p)
    };
    d.body = vec![line("a"), line("b"), line("c")];
    let l = Engine::new().layout(&d);
    let y: Vec<f32> = l.pages[0].items.iter().filter_map(|i| if let Item::Para(p) = i { Some(p.oy + p.layout.lines[0].baseline) } else { None }).collect();
    y[2] - y[1]
}

#[test]
fn labels_add_no_descent() {
    for (font, size, symbol, word) in [("Symbol", 24, true, 14.0), ("Symbol", 28, true, 15.52), ("Symbol", 40, true, 20.24), ("Wingdings", 144, true, 61.45), ("Times New Roman", 40, false, 20.28)] {
        for compat in [Some(11), None] {
            let y = pitch(font, size, symbol, compat);
            assert!((y - word).abs() < 0.1, "{font} {size} {compat:?}: {y}");
        }
    }
    // From Word 2013 on the setting does nothing.
    assert!((pitch("Times New Roman", 24, false, Some(15)) - 13.8).abs() < 0.1);
}
