//! List numbers with Chinese, Japanese or Korean characters size their line in the font of those,
//! and text at right, centred and decimal tabs counts the room between scripts (measured in Word).

use std::sync::Arc;

use quire_layout::*;
use quire_model::numbering::*;
use quire_model::*;

fn chars() -> CharProps {
    let fonts = Fonts { east_asia: Some(FontRef::Name("Microsoft JhengHei".into())), ..Fonts::all("Arial") };
    CharProps { fonts, size: Some(40), ..Default::default() }
}

fn layout(doc: &Document) -> ParaLayout {
    let l = Engine::new().layout(doc);
    let Some(Item::Para(p)) = l.pages[0].items.iter().find(|i| matches!(i, Item::Para(_))) else { panic!("no text") };
    (*p.layout).clone()
}

/// The height and baseline of a line of 20pt Arial numbered `label`.
fn numbered(label: &str) -> (f32, f32) {
    let mut doc = Document::default();
    let numbering = Arc::make_mut(&mut doc.numbering);
    numbering.abstracts.push(AbstractNum { id: 0, levels: vec![Level::new(0, NumFormat::Decimal, label, 720, 720)], multi_level_type: None, style_link: None, num_style_link: None, source_xml: None });
    numbering.nums.push(Num { id: 1, abstract_id: 0, overrides: Vec::new() });
    let mut p = Paragraph::new("Test", Arc::new(chars()));
    p.mark = Arc::new(chars());
    p.props.numbering = Some(Some(NumRef { num_id: 1, level: 0 }));
    doc.body = vec![Block::para(p)];
    let l = layout(&doc);
    (l.lines[0].height, l.lines[0].baseline)
}

#[test]
fn numbers_count_in_their_east_asian_font() {
    let (latin, east) = (numbered("%1."), numbered("第%1章"));
    // Microsoft JhengHei's ascent is 25.5pt, Arial's 18.7; the descent stays Arial's.
    assert!((east.1 - latin.1 - 6.8).abs() < 0.4, "{latin:?} {east:?}");
    assert!((east.0 - latin.0 - 6.8).abs() < 0.4, "{latin:?} {east:?}");
}

/// How far left of its stop at 250pt the text after a tab starts, and the width of its letters.
fn before_stop(align: TabAlign, text: &str) -> (f32, f32) {
    let mut doc = Document::default();
    let mut p = Paragraph::new(&format!("\t{text}"), Arc::new(chars()));
    p.props.tabs = Some(vec![TabStop { pos: 5000, align, leader: TabLeader::None }].into());
    doc.body = vec![Block::para(p)];
    let l = layout(&doc);
    (250.0 - l.xs[1], l.advs[1..].iter().sum())
}

#[test]
fn tabs_count_the_room_between_scripts() {
    let (right, letters) = before_stop(TabAlign::Right, "漢a漢a漢");
    let room = right - letters;
    assert!((room - 18.8).abs() < 1.5, "{room}");
    let (center, _) = before_stop(TabAlign::Center, "漢a漢a漢");
    assert!((center - right / 2.0).abs() < 0.1, "{center} {right}");
    let (plain, letters) = before_stop(TabAlign::Right, "漢漢");
    assert!((plain - letters).abs() < 0.1);
}

#[test]
fn a_decimal_tab_ends_a_number_at_what_follows_it() {
    let width = |s: &str| before_stop(TabAlign::Right, s).0;
    for (text, before) in [("12 kg", "12"), ("abc 12kg", "abc 12"), ("(12)", "(12"), ("1,234.5 kg", "1,234"), ("12,5", "12,5"), ("a, 12.5", "a, 12"), ("1-2", "1"), ("abc.def", "abc"), ("abc", "abc"), ("a1b2", "a1")] {
        let at = before_stop(TabAlign::Decimal, text).0;
        assert!((at - width(before)).abs() < 0.1, "{text}: {at}, not {}", width(before));
    }
}
