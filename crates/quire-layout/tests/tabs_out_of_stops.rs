//! A tab with no stop left before the right edge goes on to the next line, whatever follows it.
//! Measured in Word.
use quire_layout::{Engine, Item, LineBox};
use quire_model::*;
use std::sync::Arc;

/// The lines of `words` and what's `after` them, on lines with room for `room` points more.
fn lines(after: &str, room: f32, stop: Option<i32>, mode: u8) -> Vec<LineBox> {
    let words = "some words";
    let lay = |text: &str, width: Option<f32>, tab: i32| {
        let mut p = Paragraph::new(text, Arc::default());
        p.props.tabs = stop.map(|pos| vec![TabStop { pos, align: TabAlign::Left, leader: TabLeader::Dot }].into());
        let mut d = Document { body: vec![Block::para(p)], ..Default::default() };
        let settings = Arc::make_mut(&mut d.settings);
        settings.compat_mode = mode;
        settings.default_tab = tab;
        if let Some(w) = width {
            let s = Arc::make_mut(&mut d.final_section);
            s.margin_right = s.page_w - s.margin_left - (w * 20.0).round() as i32;
        }
        let l = Engine::new().layout(&d);
        l.pages[0].items.iter().find_map(|i| if let Item::Para(p) = i { Some(p.layout.lines.clone()) } else { None }).unwrap()
    };
    let full = lay(words, None, 720)[0].right;
    // The first default stop is just before the end of the words, the second far past the edge.
    lay(&format!("{words}{after}"), Some(full + room), ((full - 5.0) * 20.0) as i32)
}

#[test]
fn a_tab_without_a_stop_left_starts_a_line() {
    for mode in [12, 15] {
        for after in ["\t", "\t ", "\tx"] {
            let l = lines(after, 20.0, None, mode);
            assert_eq!(l.iter().map(|l| l.bytes.start).collect::<Vec<_>>(), [0, 10], "{mode} {after:?}");
        }
        // One with a stop at the edge or before it stays.
        assert_eq!(lines("\t", 20.0, Some(400), mode).len(), 2);
        let stays = |room: f32| {
            let l = lines("", 0.0, None, mode)[0].right;
            lines("\t", room, Some(((l + 10.0) * 20.0) as i32), mode).len()
        };
        assert_eq!(stays(20.0), 1);
    }
}
