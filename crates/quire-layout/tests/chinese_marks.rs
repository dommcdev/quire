//! Where a line with Chinese marks ends, by the text's language (printed by Word, lines of 20 to 21 letters).

use std::sync::Arc;

use quire_layout::{Engine, Item};
use quire_model::*;

/// How many letters the first line has, if it's `ems` wide.
fn first_line(text: &str, lang: &str, ems: f32, mode: u8, hangs: bool) -> usize {
    let style = CharProps { fonts: Fonts::all("SimSun"), size: Some(24), east_asian_lang: Some(lang.into()), ..Default::default() };
    let mut p = Paragraph::new(text, Arc::new(style));
    p.props.indent_right = Some(9360 - (ems * 240.0).round() as i32);
    p.props.extra = (!hangs).then(|| "<w:overflowPunct w:val=\"0\"/>".into());
    p.props.align = Some(Align::Justify);
    let mut doc = Document { body: vec![Block::para(p)], ..Default::default() };
    let settings = Arc::make_mut(&mut doc.settings);
    settings.compat_mode = mode;
    settings.compress_punctuation = true;
    Arc::make_mut(&mut doc.styles).default_chars.fonts.east_asia = Some(FontRef::Name("SimSun".into()));
    let layout = Engine::new().layout(&doc);
    let Some(Item::Para(p)) = layout.pages[0].items.iter().find(|i| matches!(i, Item::Para(_))) else { panic!() };
    p.layout.lines[0].clusters.len()
}

#[test]
fn marks_in_the_middle_of_their_em_keep_less_on_a_line() {
    let comma = "一二三四五六，七八九十甲乙丙丁戊己庚辛壬，癸子丑寅卯辰巳午未";
    for (lang, ems, mode, hangs, letters) in [
        ("zh-TW", 20.6, 11, false, 21),
        ("zh-TW", 20.4, 11, false, 19),
        ("zh-CN", 20.4, 11, false, 21),
        ("zh-TW", 20.2, 11, true, 21),
        ("zh-TW", 20.2, 15, false, 21),
        ("zh-TW", 19.9, 15, false, 19),
        ("zh-TW", 19.9, 15, true, 21),
        ("zh-CN", 19.9, 11, true, 21),
    ] {
        assert_eq!(first_line(comma, lang, ems, mode, hangs), letters, "{lang} {ems} {mode} {hangs}");
    }
    // After a closing mark nearly all of it may be past the edge; an opening one comes along half.
    let two = |marks: &str| format!("一二三，四五，七八，九十甲乙丙丁戊己庚{marks}壬癸子丑寅卯辰巳");
    for (marks, ems, letters) in [("）。", 20.05, 21), ("：「", 20.55, 22), ("：「", 20.45, 20)] {
        assert_eq!(first_line(&two(marks), "zh-TW", ems, 11, false), letters, "{marks} {ems}");
    }
}
