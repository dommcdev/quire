//! Word mode 15: indents that consume a line, and tabs wrapped onto their own line.
use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

fn lines(text: &str, width: i32, left: i32, hanging: i32, mark: u16) -> Vec<(usize, f32)> {
    let font = |size| {
        Arc::new(CharProps {
            fonts: Fonts::all("Arial"),
            size: Some(size),
            ..Default::default()
        })
    };
    let mut p = Paragraph::new(text, font(24));
    p.mark = font(mark);
    p.props.indent_left = Some(left);
    p.props.indent_first = Some(-hanging);
    p.props.line = Some(LineSpacing::Multiple(1.0));
    let mut doc = Document::default();
    Arc::make_mut(&mut doc.settings).compat_mode = 15;
    let section = Arc::make_mut(&mut doc.final_section);
    section.page_w = section.margin_left + width + section.margin_right;
    doc.body = vec![Block::para(p)];
    let layout = Engine::new().layout(&doc);
    layout.pages[0]
        .items
        .iter()
        .find_map(|item| match item {
            Item::Para(p) => Some(
                p.layout
                    .lines
                    .iter()
                    .map(|l| (l.clusters.len(), l.height))
                    .collect(),
            ),
            _ => None,
        })
        .unwrap()
}

#[test]
fn hanging_line_ends_at_the_margin_even_when_later_lines_start_past_it() {
    let counts = |width| {
        lines("AAAA", width, 1440, 600, 24)
            .into_iter()
            .map(|l| l.0)
            .collect::<Vec<_>>()
    };
    assert_eq!(counts(720), [1, 1, 1, 1]);
    assert_eq!(counts(1240), [2, 1, 1]);
}

#[test]
fn isolated_tab_uses_its_run_height() {
    for mark in [16, 40] {
        let rows = lines("A\tB", 420, 0, 0, mark);
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0].1, rows[1].1);
    }
}
