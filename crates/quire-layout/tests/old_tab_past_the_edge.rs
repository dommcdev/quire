//! Before Word 2013, too, a tab that starts at the right edge or past it goes on to the next line,
//! whether or not a stop is left, except on a line that one of the paragraph's own stops has run on.
//! Measured in Word with 12 pt Times New Roman, whose digits are 6 pt wide, in a column of 468 pt.
use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

/// How many lines there are of so many digits and what's `after` them.
fn lines(digits: usize, after: &str, stop: Option<(TabAlign, i32)>, mode: u8) -> usize {
    let mut p = Paragraph::new(&format!("{}{after}", "1".repeat(digits)), Arc::new(CharProps { fonts: Fonts::all("Times New Roman"), size: Some(24), ..Default::default() }));
    p.props.tabs = stop.map(|(align, pos)| vec![TabStop { pos, align, leader: TabLeader::None }].into());
    let mut doc = Document { body: vec![Block::para(p)], ..Default::default() };
    Arc::make_mut(&mut doc.settings).compat_mode = mode;
    let s = Arc::make_mut(&mut doc.final_section);
    (s.page_w, s.margin_left, s.margin_right) = (12240, 1440, 1440);
    let l = Engine::new().layout(&doc);
    l.pages[0].items.iter().find_map(|i| if let Item::Para(p) = i { Some(p.layout.lines.len()) } else { None }).unwrap()
}

#[test]
fn a_tab_from_the_edge_starts_a_line() {
    for mode in [11, 14, 15] {
        // The spaces hang past the edge; the first tab gets to the default stop at the edge.
        for (digits, after) in [(77, "   \t"), (78, "\t"), (77, "\t\t"), (77, "   \t\t")] {
            assert_eq!(lines(digits, after, None, mode), 2, "{mode} {digits} {after:?}");
        }
        for after in ["\t", "   \t"] {
            assert_eq!(lines(70, after, None, mode), 1, "{mode} {after:?}");
        }
        assert_eq!(lines(77, "\t", None, mode), 1, "{mode}");
    }
}

#[test]
fn a_stop_past_the_edge_counts_only_from_before_it() {
    for mode in [11, 14] {
        for align in [TabAlign::Left, TabAlign::Right] {
            let stop = Some((align, 10000));
            for after in ["\t", "\t\t", "\tx"] {
                assert_eq!(lines(77, after, stop, mode), 1, "{mode} {align:?} {after:?}");
                assert_eq!(lines(77, &format!("   {after}"), stop, mode), 2, "{mode} {align:?} {after:?}");
            }
        }
    }
}
