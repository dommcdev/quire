//! `suppressTopSpacing` ("ignore minimum line height for first line on page") leaves the first line
//! 9.6 pt of its set height, whatever its font, and keeps the space before (measured in Word).
use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

#[test]
fn the_first_line_of_a_page_ignores_a_set_line_height() {
    let second_line = |line: LineSpacing, on: bool| {
        let mut p = Paragraph::new("A", Arc::new(CharProps { size: Some(24), ..Default::default() }));
        (p.props.line, p.props.space_before, p.props.space_after) = (Some(line), Some(480), Some(0));
        let mut d = Document { body: vec![Block::para(p), Block::para(Paragraph::new("B", Arc::default()))], ..Default::default() };
        let st = Arc::make_mut(&mut d.settings);
        (st.suppress_top_spacing, st.compat_mode) = (on, 11);
        let l = Engine::new().layout(&d);
        l.pages[0].items.iter().filter_map(|i| if let Item::Para(p) = i { Some(p.oy + p.layout.lines[0].top) } else { None }).nth(1).unwrap()
    };
    let cut = |line| second_line(line, false) - second_line(line, true);
    assert!((cut(LineSpacing::AtLeast(720)) - 26.4).abs() < 0.01);
    assert!((cut(LineSpacing::Exact(720)) - 19.2).abs() < 0.01);
    assert_eq!(cut(LineSpacing::Exact(200)), 0.0);
    assert_eq!(cut(LineSpacing::Multiple(3.0)), 0.0);
    assert!((second_line(LineSpacing::AtLeast(720), true) - 105.6).abs() < 0.01);
}
