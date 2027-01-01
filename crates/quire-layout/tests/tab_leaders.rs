use std::sync::Arc;

use quire_layout::{Engine, Item};
use quire_model::*;

#[test]
fn arial_dot_leaders_use_the_printed_glyph_advance() {
    // Word's "Left / Center / Right" line in compat/03-lists-indents:
    // the Arial 11 pt leader has a pitch of 26 printer dots (3.12 pt).
    let style = CharProps {
        fonts: Fonts::all("Arial"),
        size: Some(22),
        ..Default::default()
    };
    let mut p = Paragraph::new("Left\tCenter\tRight", Arc::new(style));
    p.props.tabs = Some(Arc::from([
        TabStop {
            pos: 4680,
            align: TabAlign::Center,
            leader: TabLeader::Dot,
        },
        TabStop {
            pos: 9360,
            align: TabAlign::Right,
            leader: TabLeader::Dot,
        },
    ]));
    let mut doc = Document::default();
    doc.body = vec![Block::para(p)];
    let layout = Engine::new().layout(&doc);
    let leaders = layout.pages[0]
        .items
        .iter()
        .find_map(|item| match item {
            Item::Para(p) => Some(&p.layout.leaders),
            _ => None,
        })
        .unwrap();
    assert_eq!(leaders.len(), 2);
    for leader in leaders {
        let pitch = leader.w / leader.text.chars().count() as f32;
        assert!((pitch - 3.12).abs() < 0.006, "leader pitch {pitch}");
    }
}

#[test]
fn printed_leaders_fill_to_the_grid_with_spaces() {
    // Word's leaders1.docx: Arial 11, "0 X", a right dot tab at 9000 twips and "9".
    // The printed cursor is at 738 dots, the first dot on the 26-dot grid at 754, and
    // Word prints a space filling each side of the 136 dots.
    let style = CharProps { fonts: Fonts::all("Arial"), size: Some(22), ..Default::default() };
    let mut p = Paragraph::new("0 X\t9", Arc::new(style));
    p.props.tabs = Some(Arc::from([TabStop { pos: 9000, align: TabAlign::Right, leader: TabLeader::Dot }]));
    let mut doc = Document::default();
    doc.body = vec![Block::para(p)];
    let layout = Engine::new().layout(&doc);
    let pp = layout.pages[0].items.iter().find_map(|item| match item { Item::Para(p) => Some(p), _ => None }).unwrap();
    let leader = &pp.layout.leaders[0];
    let (cursor, text, advances, starts) = leader.printed(pp.edge(), pp.layout.printed(0)).unwrap();
    assert_eq!(cursor, 738);
    assert_eq!(text, format!(" {} ", ".".repeat(136)));
    assert_eq!(advances.first(), Some(&16));
    assert!(advances[1..137].iter().all(|&a| a == 26));
    assert_eq!(starts, vec![0, 1, 33, 65, 97, 129, 137]);
}
