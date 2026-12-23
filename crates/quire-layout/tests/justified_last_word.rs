//! From Word 2013 on a justified line's spaces shrink to keep a word that's slightly too wide,
//! also when it's the paragraph's last one or a break follows. Measured in Word.

use std::sync::Arc;

use quire_layout::{Engine, Item};
use quire_model::*;

/// How many lines `text` takes in `room` twips, and the first one's width.
fn lines(text: &str, room: i32, mode: u8) -> (usize, f32) {
    let mut p = Paragraph::new(text, Arc::default());
    p.props.align = Some(Align::Justify);
    let mut doc = Document { body: vec![Block::para(p)], ..Default::default() };
    let s = Arc::make_mut(&mut doc.final_section);
    s.page_w = s.margin_left + s.margin_right + room;
    Arc::make_mut(&mut doc.settings).compat_mode = mode.into();
    let l = Engine::new().layout(&doc);
    let paras: Vec<_> = l.pages.iter().flat_map(|p| &p.items).filter_map(|i| if let Item::Para(p) = i { Some(p) } else { None }).collect();
    (paras.iter().map(|p| p.lines.len()).sum(), paras[0].layout.lines[0].right)
}

#[test]
fn the_last_word_is_kept_too() {
    let text = "Studien oder Forschungsprojekten teilnehmen oder vor kurzem teilgenommen haben.";
    let width = |t: &str| lines(t, 20_000, 14).1;
    let space = width("a a") - width("aa");
    // Nine spaces that shrink by a tenth, or by two fifths.
    let room = |share: f32| ((width(text) - space * 9.0 * share) * 20.0) as i32;
    assert_eq!(lines(text, room(0.4), 15).0, 2);
    assert_eq!(lines(text, room(0.1), 14).0, 2);
    let (n, right) = lines(text, room(0.1), 15);
    assert_eq!(n, 1);
    assert!((right * 20.0 - room(0.1) as f32).abs() < 1.5, "{right}");
    assert_eq!(lines(&format!("{text}\n"), room(0.1), 15).0, lines(&format!("{text}\n"), 20_000, 15).0);
}
