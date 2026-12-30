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
