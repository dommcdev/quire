//! Korean text, measured in Word: how wide its letters and spaces are, and where its lines break.
use std::sync::Arc;

use quire_layout::{Engine, Item, ParaLayout};
use quire_model::*;

fn layout(text: &str, font: &str, props: ParaProps, settings: Settings) -> (Arc<ParaLayout>, Vec<String>) {
    let mut p = Paragraph::new(text, Arc::new(CharProps { fonts: Fonts::all(font), size: Some(24), ..Default::default() }));
    p.props = props;
    let mut doc = Document { body: vec![Block::para(p)], settings: settings.into(), ..Default::default() };
    // As Korean documents have.
    Arc::make_mut(&mut doc.styles).default_chars.fonts.east_asia = Some(FontRef::Name("Batang".into()));
    let out = Engine::new().layout(&doc);
    let l = out.pages[0].items.iter().find_map(|i| if let Item::Para(p) = i { Some(p.layout.clone()) } else { None }).unwrap();
    let chars: Vec<char> = text.chars().collect();
    let lines = l.lines.iter().map(|l| chars[l.clusters.start as usize..l.clusters.end as usize].iter().collect::<String>().trim().to_owned()).collect();
    (l, lines)
}

/// The lines of `text` in a column some ten letters wide.
fn lines(text: &str, whole: Option<bool>) -> Vec<String> {
    layout(text, "Batang", ParaProps { indent_right: Some(9360 - 2420), word_wrap: whole, ..Default::default() }, Settings::default()).1
}

#[test]
fn letters_are_an_em_wide() {
    for font in ["Batang", "바탕", "Dotum", "Gulim", "Malgun Gothic", "SimSun", "Times New Roman"] {
        let l = layout("가나다", font, ParaProps::default(), Settings::default()).0;
        assert!(l.advs[..3].iter().all(|a| (a - 12.0).abs() < 0.01), "{font}: {:?}", l.advs);
    }
    // Batang's own digits and full stop.
    let l = layout("1.", "Batang", ParaProps::default(), Settings::default()).0;
    assert!((l.advs[0] - 7.15).abs() < 0.02 && (l.advs[1] - 3.5).abs() < 0.02, "{:?}", l.advs);
}

#[test]
fn lines_break_between_words() {
    for word in ["마바사아자차", "마바사(아자차카", "마바사,아자차카", "ABC마바사아자", "마바사ABC아자차"] {
        assert_eq!(lines(&format!("가나다라 {word} 끝"), None)[0], "가나다라", "{word}");
    }
    // They do break beside Chinese letters and after hyphens.
    assert_eq!(lines("가나다라 마바漢字사아자 끝", None)[..2], ["가나다라 마바漢字", "사아자 끝"]);
    assert_eq!(lines("가나다라 마바사-아자차카 끝", None)[..2], ["가나다라 마바사-", "아자차카 끝"]);
}

#[test]
fn lines_break_anywhere_without_word_wrap() {
    assert_eq!(lines("가나다라 마바사아자차 끝", Some(false))[..2], ["가나다라 마바사아자", "차 끝"]);
    assert_eq!(lines("가나다라 漢字人民ABCDEF 끝", Some(false))[..2], ["가나다라 漢字人民AB", "CDEF 끝"]);
}

#[test]
fn balanced_spaces_beside_letters_are_half_as_wide() {
    let spaces = |font: &str, balance| {
        let l = layout("가 나 a b", font, ParaProps::default(), Settings { balance_double_byte: balance, ..Default::default() }).0;
        [1, 3, 5].map(|k| (l.advs[k] * 10.0).round() / 10.0)
    };
    assert_eq!(spaces("Batang", true), [6.0, 6.0, 4.0]);
    assert_eq!(spaces("Batang", false), [4.0, 4.0, 4.0]);
    assert_eq!(spaces("Times New Roman", true), [3.0, 3.0, 3.0]);
}
