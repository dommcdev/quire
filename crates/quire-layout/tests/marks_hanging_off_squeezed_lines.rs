//! Before Word 2013 a mark hangs past the end of a line whose spaces are squeezed too, a Western one
//! only if more text follows it in the paragraph, and spaces beside East Asian letters keep their
//! width. Measured in Word.
use std::sync::Arc;

use quire_layout::{Engine, Item};
use quire_model::*;

/// Whether the word before `mark` stays on the first line of 14pt SimSun, `over` points too long
/// for it, with `more` after the mark.
fn fits(line: &str, more: &str, over: f32, compress: bool) -> bool {
    let name = || Some(FontRef::Name("SimSun".into()));
    let fonts = Fonts { ascii: name(), h_ansi: name(), east_asia: name(), ..Default::default() };
    let mut doc = Document::default();
    let settings = Arc::make_mut(&mut doc.settings);
    (settings.compat_mode, settings.compress_punctuation, settings.balance_double_byte) = (12, compress, true);
    Arc::make_mut(&mut doc.styles).default_chars.fonts = fonts.clone();
    let s = &doc.final_section;
    let room = (s.page_w - s.margin_left - s.margin_right) as f32 / 20.0;
    let long: f32 = line.chars().map(|c| if c.is_ascii() { 7.0 } else { 14.0 }).sum();
    let props = CharProps { fonts, size: Some(28), east_asian_lang: Some("zh-CN".into()), ..Default::default() };
    let mut p = Paragraph::new(&format!("{line}{more}"), Arc::new(props));
    p.props = ParaProps { indent_right: Some(((room - long + over) * 20.0) as i32), ..Default::default() };
    doc.body = vec![Block::para(p)];
    let l = Engine::new().layout(&doc);
    let Some(Item::Para(p)) = l.pages[0].items.iter().find(|i| matches!(i, Item::Para(_))) else { panic!() };
    let end = p.layout.lines[0].clusters.end as usize;
    p.layout.shaped.clusters[end - 1].end as usize >= line.len()
}

#[test]
fn a_mark_hangs_past_squeezed_spaces_unless_it_ends_the_paragraph() {
    // Its eight spaces can give 28 points, and the mark is 7 wide.
    let line = "aaaaaa bbbbbb cccccc dddddd eeeeee ffffff gggggg hhhhhh xxxxxxxx";
    for mark in [".", ","] {
        let line = format!("{line}{mark}");
        assert!(fits(&line, "", 25.0, true) && !fits(&line, "", 30.0, true));
        assert!(fits(&line, " zzz zzz", 34.0, true) && !fits(&line, " zzz zzz", 37.0, true));
        // Unsqueezed lines have it hang either way.
        assert!(fits(&line, "", 6.5, false) && fits(&line, " zzz zzz", 6.5, false) && !fits(&line, "", 8.0, false));
    }
    assert!(fits(&format!("{line}。"), "", 40.0, true));
}

#[test]
fn spaces_beside_east_asian_letters_arent_squeezed() {
    assert!(!fits("一二三四五六 七八九十一二 三四五六七八九十 一二三四 xxxxxxxx.", "", 3.0, true));
}
