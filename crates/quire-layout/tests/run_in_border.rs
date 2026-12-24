//! Before Word 2013 the last line of paragraphs run together by hidden marks has the bottom border
//! of the paragraph it ends, when nothing visible of the others is in it. It takes no room (measured
//! in Word).
use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

/// The left ends of the lines drawn, and where the last paragraph starts.
fn lines(first: &str, hidden: &str, bordered: bool, mode: u16) -> (Vec<f32>, f32) {
    let mut a = Paragraph::new(first, Arc::default());
    let style = CharProps { hidden: Some(true), ..Default::default() };
    a.text.push_str(hidden);
    a.runs.push(Run { end: a.text.len() as u32, props: Arc::new(style.clone()) });
    a.mark = Arc::new(style);
    let mut b = Paragraph::default();
    if bordered {
        b.props.borders = Some(Borders { bottom: Some(Border::single(12, Rgb(0))), ..Default::default() });
    }
    b.props.indent_left = Some(1000);
    let mut d = Document { body: vec![Block::para(a), Block::para(b), Block::para(Paragraph::new("x", Arc::default()))], ..Default::default() };
    let settings = Arc::make_mut(&mut d.settings);
    settings.compat_mode = mode as _;
    let l = Engine::new().layout(&d);
    let items = &l.pages[0].items;
    let last = items.iter().filter_map(|i| if let Item::Para(p) = i { Some(p.oy) } else { None }).next_back().unwrap();
    (items.iter().filter_map(|i| if let Item::Line { x, .. } = i { Some(*x) } else { None }).collect(), last)
}

#[test]
fn a_last_line_of_its_own_has_its_border() {
    let br = "a\n";
    let (own, y) = lines(br, "", true, 14);
    // From 48.6 past the margin.
    assert!(own.len() == 1 && (own[0] - 72.0 - 48.6).abs() < 0.2, "{own:?}");
    assert_eq!(y, lines(br, "", false, 14).1);
    assert_eq!(lines(br, "not shown", true, 14).0.len(), 1);
    assert!(lines("a", "", true, 14).0.is_empty());
    assert!(lines(br, "", true, 15).0.is_empty());
}
