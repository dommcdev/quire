//! The space before a paragraph that starts a page is merged with the space after the one before
//! it, except in documents whose spaces add up (measured in Word).
use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

/// How far below the top of the second page its paragraph, with 12pt before, starts.
fn top(after: i32, adds_up: bool, section: bool) -> f32 {
    let mut a = Paragraph::new("One", Arc::default());
    a.props.space_after = Some(after * 20);
    let mut b = Paragraph::new("Two", Arc::default());
    b.props.space_before = Some(240);
    let mut d = Document::default();
    if section {
        a.section = Some(d.final_section.clone());
    } else {
        b.props.page_break_before = Some(true);
    }
    d.body = vec![Block::para(a), Block::para(b)];
    let s = Arc::make_mut(&mut d.settings);
    s.compat_mode = 14;
    s.do_not_use_html_auto_spacing = adds_up;
    let l = Engine::new().layout(&d);
    assert_eq!(l.pages.len(), 2);
    let Some(Item::Para(p)) = l.pages[1].items.first() else { panic!() };
    p.top() - l.pages[1].margin_top
}

#[test]
fn spaces_that_add_up_keep_the_space_before() {
    for section in [false, true] {
        for (after, merged) in [(0, 12.0), (6, 6.0), (12, 0.0), (20, 0.0)] {
            assert!((top(after, false, section) - merged).abs() < 0.05, "{section} {after}");
            assert!((top(after, true, section) - 12.0).abs() < 0.05, "{section} {after}");
        }
    }
}
