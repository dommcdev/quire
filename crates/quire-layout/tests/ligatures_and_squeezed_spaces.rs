//! Ligatures of a font, and how far the spaces of a justified line are squeezed for another word
//! (measured in Word).
use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

/// The width of each line of `text` in Carlito, `room` points wide, and how many bytes are in the first.
fn lay_out(text: &str, room: f32, align: Align, change: impl Fn(&mut CharProps, &mut Settings)) -> (f32, usize) {
    let mut props = CharProps { fonts: Fonts::all("Carlito"), size: Some(22), ..Default::default() };
    let mut doc = Document::default();
    let settings = Arc::make_mut(&mut doc.settings);
    settings.compat_mode = 15;
    change(&mut props, settings);
    let sect = Arc::make_mut(&mut doc.final_section);
    let full = sect.page_w - sect.margin_left - sect.margin_right;
    let mut p = Paragraph::new(text, Arc::new(props));
    p.props.align = Some(align);
    p.props.indent_right = Some(full - (room * 20.0).round() as i32);
    doc.body = vec![Block::para(p)];
    let l = Engine::new().layout(&doc);
    let line = l.pages[0].items.iter().find_map(|i| if let Item::Para(p) = i { Some(p.layout.lines[0].clone()) } else { None }).unwrap();
    (line.right - line.left, line.clusters.end as usize)
}

#[test]
fn ligatures_are_used_if_asked_for() {
    let width = |change: &dyn Fn(&mut CharProps, &mut Settings)| lay_out("ffff", 300.0, Align::Left, change).0;
    let plain = width(&|_, _| ());
    // Two of them, each narrower than its letters.
    let ligatures = width(&|c, _| c.ligatures = Some(true));
    assert!((plain - ligatures - 0.6).abs() < 0.1, "{plain} {ligatures}");
    assert_eq!(width(&|c, _| c.ligatures = Some(false)), plain);
    assert_eq!(width(&|c, s| (c.ligatures, s.no_ligatures) = (Some(true), true)), plain);
    // Letters set apart have none.
    let apart = width(&|c, _| c.spacing = Some(10));
    assert_eq!(width(&|c, _| (c.ligatures, c.spacing) = (Some(true), Some(10))), apart);
}

#[test]
fn spaces_are_squeezed_by_at_most_half_of_what_they_would_be_stretched() {
    let space = lay_out("a a", 300.0, Align::Left, |_, _| ()).0 - lay_out("aa", 300.0, Align::Left, |_, _| ()).0;
    // Whether `last` stays on a line after `n` spaces that have to be squeezed by `share`.
    let stays = |n: usize, last: &str, share: f32| {
        let text = format!("0000 {}{last}", "aaa ".repeat(n - 1));
        let room = lay_out(&text, 500.0, Align::Left, |_, _| ()).0 - share * space * n as f32;
        lay_out(&format!("{text} zz zz zz zz zz zz zz zz zz"), room, Align::Justify, |_, _| ()).1 >= text.len()
    };
    for (n, last, most) in [(1, "i", 0.24), (3, "i", 0.24), (4, "i", 0.19), (6, "i", 0.12), (8, "ll", 0.13), (12, "lllll", 0.17), (16, "lllll", 0.13), (8, "mmmmmm", 0.24)] {
        assert!(stays(n, last, most - 0.02), "{n} {last}");
        assert!(!stays(n, last, most + 0.04), "{n} {last}");
    }
}
