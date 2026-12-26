use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

// Five 15 pt lines. Both borders take 5 pt including space.
fn chunks(mode: u8, room: i32, keep: bool) -> Vec<(usize, usize, f32)> {
    let mut doc = Document::default();
    let settings = Arc::make_mut(&mut doc.settings);
    (settings.compat_mode, settings.no_compat_mode) = (mode, false);
    let s = &doc.final_section;
    let mut filler = Paragraph::new("F", Arc::default());
    filler.props.line = Some(LineSpacing::Exact(s.page_h - s.margin_top - s.margin_bottom - room * 20));
    filler.props.space_after = Some(0);
    let mut p = Paragraph::new("A\nB\nC\nD\nE", Arc::default());
    p.props.line = Some(LineSpacing::Exact(300));
    p.props.widow_control = Some(false);
    p.props.keep_lines = Some(keep);
    p.props.space_before = Some(0);
    let border = Some(Border { style: BorderStyle::Single, size: 8, space: 4, color: Color::Auto });
    p.props.borders = Some(Borders { top: border, bottom: border, ..Default::default() });
    doc.body = vec![Block::para(filler), Block::para(p)];
    let layout = Engine::new().layout(&doc);
    let mut result = Vec::new();
    for (page, pg) in layout.pages.iter().enumerate() {
        for item in &pg.items {
            if let Item::Para(pp) = item && pp.path[0] == 1 {
                result.push((page, pp.lines.len(), pp.line_top(pp.lines.start as usize) - s.margin_top as f32 / 20.0));
            }
        }
    }
    result
}

#[test]
fn top_border_moves_with_the_first_line() {
    for mode in [11, 14, 15] {
        assert_eq!(chunks(mode, 18, false), [(1, 5, 5.0)]);
    }
}

#[test]
fn legacy_split_reserves_the_bottom_border() {
    for mode in [11, 14] {
        assert_eq!(chunks(mode, 23, false), [(1, 5, 5.0)]);
    }
    assert_eq!(chunks(15, 23, false)[1], (1, 4, 0.0));
}

#[test]
fn the_last_line_needs_the_bottom_border() {
    for mode in [14, 15] {
        assert_eq!(chunks(mode, 84, false)[1], (1, 1, 0.0));
        assert_eq!(chunks(mode, 84, true), [(1, 5, 5.0)]);
        assert_eq!(chunks(mode, 85, true)[0].1, 5);
    }
}
