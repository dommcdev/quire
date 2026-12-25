//! A page break ending its paragraph goes on the next page, and breaks again there, when its line
//! doesn't fit; with more after it, or as a column break, it stays on a full page. Measured in Word
//! (modes 11, 14 and 15).

use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

fn para(text: &str, height: f32) -> Paragraph {
    let mut p = Paragraph::new(text, Arc::default());
    p.props = ParaProps { line: Some(LineSpacing::Exact((height * 20.0) as _)), space_before: Some(0), space_after: Some(0), ..Default::default() };
    p
}

/// The page, from 1, of the last text of a document whose first page has `room` points left for the
/// 12 pt lines of `paras`.
fn last_page(compat_mode: u8, room: f32, paras: &[&str]) -> usize {
    let mut d = Document::default();
    Arc::make_mut(&mut d.settings).compat_mode = compat_mode;
    d.body = (0..31).map(|_| para("x", 20.0)).chain([para("x", 28.0 - room)]).chain(paras.iter().map(|t| para(t, 12.0))).map(Block::para).collect::<Vec<_>>().into();
    Engine::new().layout(&d).pages.len()
}

#[test]
fn a_page_break_ending_its_paragraph_has_to_fit() {
    for mode in [11, 14, 15] {
        assert_eq!(last_page(mode, 13.0, &["\u{c}", "after"]), 2, "mode {mode}: fits");
        for room in [9.0, 5.0, 0.0] {
            assert_eq!(last_page(mode, room, &["\u{c}", "after"]), 3, "mode {mode}, {room} pt");
            assert_eq!(last_page(mode, room, &["\u{c}after"]), 2, "mode {mode}, {room} pt: text after it");
            assert_eq!(last_page(mode, room, &["\u{b}", "after"]), 2, "mode {mode}, {room} pt: column break");
        }
    }
}

#[test]
fn a_break_line_with_text_after_it_leaves_the_line_above_on_the_page() {
    for mode in [11, 14, 15] {
        // Orphan control doesn't ask for room for the break's line.
        assert_eq!(last_page(mode, 20.0, &["aa\n\u{c}after"]), 2, "mode {mode}");
        assert_eq!(last_page(mode, 20.0, &["aa\n\u{c}", "after"]), 3, "mode {mode}: only the mark after it");
    }
}

/// After a line whose spacing hangs past the bottom margin.
#[test]
fn a_break_below_the_margin_stays_from_word_2013_on() {
    for (mode, pages) in [(11, 3), (14, 3), (15, 2)] {
        let mut d = Document::default();
        Arc::make_mut(&mut d.settings).compat_mode = mode;
        let mut hanging = para("x", 0.0);
        hanging.props.line = Some(LineSpacing::Multiple(3.0));
        d.body = (0..31).map(|_| para("x", 20.0)).chain([para("x", 10.0), hanging, para("\u{c}after", 12.0)]).map(Block::para).collect::<Vec<_>>().into();
        assert_eq!(Engine::new().layout(&d).pages.len(), pages, "mode {mode}");
    }
}

#[test]
fn a_heading_stays_with_a_page_break_that_fits_without_its_space_before() {
    for mode in [11, 14, 15] {
        let heading_page = |room: f32| {
            let mut d = Document::default();
            Arc::make_mut(&mut d.settings).compat_mode = mode;
            let mut heading = para("heading", 12.0);
            heading.props.keep_next = Some(true);
            let mut brk = para("\u{c}", 12.0);
            brk.props.space_before = Some(280);
            d.body = (0..30).map(|_| para("x", 20.0)).chain([para("x", 36.0 - room), heading, brk, para("end", 12.0)]).map(Block::para).collect::<Vec<_>>().into();
            let l = Engine::new().layout(&d);
            1 + l.pages.iter().position(|p| p.items.iter().any(|i| matches!(i, Item::Para(pp) if pp.layout.shaped.text.starts_with("heading")))).unwrap()
        };
        assert_eq!([11.0, 13.0, 20.0, 26.0].map(heading_page), [2, 1, 1, 1], "mode {mode}");
    }
}
