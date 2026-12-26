use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

#[test]
fn keep_lines_fits_only_through_the_forced_break() {
    let mut engine = Engine::new();
    for mode in [11, 14, 15] {
        for br in [COLUMN_BREAK, PAGE_BREAK] {
            for room in [599, 600, 601] {
                let mut doc = Document::default();
                Arc::make_mut(&mut doc.settings).compat_mode = mode;
                let s = Arc::make_mut(&mut doc.final_section);
                s.columns = 2;
                s.page_h = s.margin_top + s.margin_bottom + 3600;
                let mut fill = Paragraph::new("fill", Arc::default());
                fill.props.line = Some(LineSpacing::Exact(3600 - room));
                let mut kept = Paragraph::new(&format!("A\nB{br}C\nD"), Arc::default());
                kept.props.line = Some(LineSpacing::Exact(300));
                kept.props.keep_lines = Some(true);
                doc.body = vec![Block::para(fill), Block::para(kept)];
                let layout = engine.layout(&doc);
                // Word fits A and B in exactly 30 pt. One twip less moves both
                // to the second column; C and D always follow the forced break.
                let first = layout.pages[0].items.iter().find_map(|item| match item {
                    Item::Para(p) if p.path[0] == 1 => Some((p.x > 200.0, p.lines.len())),
                    _ => None,
                });
                assert_eq!(first, Some((room < 600, 2)), "{mode} {br:?} {room}");
            }
        }
    }
}
