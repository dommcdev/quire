//! Soft hyphens, which Persian text has as half spaces, and heading rows at the end of a page.
//! Measured in Word.
use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

/// A paragraph of these runs (text, half points, `w:rtl`), with `room` twips on the right left out.
fn lay(runs: &[(&str, u32, bool)], room: i32) -> Arc<ParaLayout> {
    let mut p = Paragraph::new("", Arc::default());
    p.props = ParaProps { bidi: Some(true), indent_right: Some(room), ..Default::default() };
    for (t, size, rtl) in runs {
        p.text.push_str(t);
        let props = CharProps { rtl: Some(*rtl), fonts: Fonts::all("Arial"), size: Some(*size as _), cs_size: Some(*size as _), ..Default::default() };
        p.runs.push(Run { end: p.text.len() as u32, props: Arc::new(props) });
    }
    let l = Engine::new().layout(&Document { body: vec![Block::para(p)], ..Default::default() });
    let Item::Para(p) = &l.pages[0].items[0] else { panic!() };
    p.layout.clone()
}

#[test]
fn a_soft_hyphen_makes_no_line_higher() {
    for text in ["ab", "بب"] {
        let height = |l: Arc<ParaLayout>| l.lines[0].height;
        let plain = height(lay(&[(text, 24, true), (text, 24, true)], 0));
        assert_eq!(height(lay(&[(text, 24, true), ("\u{ad}", 72, true), (text, 24, true)], 0)), plain);
        assert_eq!(height(lay(&[(text, 24, true), ("\u{ad}", 72, true)], 0)), plain);
    }
}

#[test]
fn a_line_read_from_the_right_ends_in_a_hyphen_left_of_it() {
    let word = "ببببب";
    let line = |rtl| lay(&[(word, 24, true), ("\u{ad}", 24, rtl)].repeat(30), 0);
    let l = line(true);
    let first = l.lines[0].clusters.start as usize..l.lines[0].clusters.end as usize;
    let left = first.clone().map(|k| l.xs[k]).fold(f32::MAX, f32::min);
    let hyphen = l.leaders.iter().find(|h| h.line == 0).unwrap();
    assert!((hyphen.x + hyphen.w - left).abs() < 0.1, "{} {} {left}", hyphen.x, hyphen.w);
    // That of a left-to-right run breaks the line all the same, without a hyphen.
    let l = line(false);
    assert!(l.lines.len() > 1 && l.leaders.is_empty());
}

#[test]
fn letters_dont_join_across_a_soft_hyphen() {
    let width = |between: &str| {
        let l = lay(&[("ب", 24, true), (between, 24, true), ("ب", 24, true)], 0);
        l.lines[0].right - l.lines[0].left
    };
    // (Arial's beh alone is much wider than at the start of a word; where there's no Arial there's nothing to tell.)
    if FontSystem::new().is_installed("Arial") {
        assert!(width("\u{ad}") > width("\u{200d}") + 1.0);
    }
}

/// The rows on the first page, of a table with four heading rows and the room for three of them.
fn rows_before_the_break(compat: u8) -> usize {
    let mut d = Document::default();
    Arc::make_mut(&mut d.settings).compat_mode = compat;
    let line = |text: &str, height: i32| {
        let mut p = Paragraph::new(text, Arc::default());
        p.props.line = Some(LineSpacing::Exact(height));
        Block::para(p)
    };
    let s = &d.final_section;
    let room = s.page_h - s.margin_top - s.margin_bottom;
    let mut t = Table::new(8, 1, 6000, Arc::default());
    t.props.borders = None;
    for (i, row) in t.rows.iter_mut().enumerate() {
        row.props.header = i < 4;
        row.cells[0].blocks = vec![line("r", 200)];
    }
    d.body = vec![line("filler", room - 700), Block::Table(Arc::new(t))];
    let l = Engine::new().layout(&d);
    l.pages[0].items.iter().filter(|i| matches!(i, Item::Para(p) if p.layout.shaped.text.starts_with('r'))).count()
}

#[test]
fn heading_rows_part_at_the_end_of_a_page_before_word_2013() {
    assert_eq!([11, 14, 15].map(rows_before_the_break), [3, 3, 0]);
}
