//! What Word sets Chinese, Japanese and Korean text in when it doesn't have the font: measured in Word by the
//! heights of lines at 22pt.
use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

fn height(font: &str, listed: Option<(u8, bool)>, alt: Option<&str>, text: &str, latin: &str) -> f32 {
    let mut d = Document::default();
    d.listed_fonts = Arc::new(listed.map(|(charset, roman)| ListedFont { name: font.into(), roman, charset }).into_iter().collect());
    d.font_alts = alt.map(|a| (font.into(), a.into())).into_iter().collect::<Vec<_>>().into();
    let name = |n: &str| Some(FontRef::Name(n.into()));
    let fonts = Fonts { ascii: name(latin), h_ansi: name(latin), east_asia: name(font), cs: None };
    d.body = vec![Block::para(Paragraph::new(text, Arc::new(CharProps { fonts, size: Some(44), ..Default::default() })))];
    let l = Engine::new().layout(&d);
    l.pages[0].items.iter().find_map(|i| if let Item::Para(p) = i { Some(p.layout.lines[0].height) } else { None }).unwrap()
}

#[test]
fn the_character_set_tells_the_stand_in() {
    for (font, listed, alt, word) in [
        ("甲乙", Some((0x86, true)), None, 33.1),
        ("甲乙", Some((0x86, false)), None, 43.7),
        ("甲乙", Some((0x88, false)), None, 44.0),
        ("甲乙", Some((0x81, false)), None, 44.1),
        ("甲乙", Some((0x80, true)), None, 42.6),
        // The font table's alternative comes first, but some fonts have a stand-in of their own.
        ("甲乙", Some((0x88, false)), Some("SimSun"), 33.1),
        ("STXihei", Some((0x88, false)), Some("SimSun"), 43.7),
        ("华文楷体", Some((0x81, false)), None, 43.7),
        ("標楷體", Some((0x88, false)), None, 43.7),
        // Not in the font table.
        ("标题字体", None, None, 42.6),
        ("仿宋_GB2312", None, None, 33.1),
    ] {
        let h = height(font, listed, alt, "中文", "Calibri");
        assert!((h - word).abs() < 0.4, "{font} {listed:?} {alt:?}: {h}, Word {word}");
    }
}

#[test]
fn latin_letters_in_the_font_have_the_stand_in_too() {
    assert!((height("標楷體", Some((0x88, false)), None, "Hag", "標楷體") - 43.7).abs() < 0.4);
}
