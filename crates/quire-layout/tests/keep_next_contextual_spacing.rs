//! Word fits kept paragraphs using the gap left after contextual spacing, even across a table edge.
use quire_layout::Engine;
use quire_model::*;
use std::sync::Arc;

#[test]
fn keep_next_counts_only_visible_spacing() {
    let mut eng = Engine::new();
    for mode in [11, 14, 15] {
        for table in [false, true] {
            for contextual in [false, true] {
                let mut doc = Document::default();
                Arc::make_mut(&mut doc.settings).compat_mode = mode;
                let s = &doc.final_section;
                // Word fits two 16pt lines in exactly 32pt with 6pt suppressed after A,
                // or in 38pt with 18pt suppressed on both sides of the table edge.
                let room = if table { 760 } else { 640 };
                let mut fill = Paragraph::new("fill", Arc::default());
                fill.props.line = Some(LineSpacing::Exact(
                    s.page_h - s.margin_top - s.margin_bottom - room,
                ));
                let mut a = Paragraph::new("A", Arc::default());
                a.props.line = Some(LineSpacing::Exact(320));
                a.props.keep_next = Some(true);
                a.props.space_after = Some(if table { 360 } else { 120 });
                a.props.contextual_spacing = Some(contextual);
                let mut b = Paragraph::new("B", Arc::default());
                b.props.line = Some(LineSpacing::Exact(320));
                let next = if table {
                    b.props.space_before = Some(360);
                    b.props.contextual_spacing = Some(contextual);
                    let mut t = Table::new(1, 1, 6000, Arc::default());
                    t.rows[0].cells[0].blocks = vec![Block::para(b)];
                    Block::Table(Arc::new(t))
                } else {
                    Block::para(b)
                };
                doc.body = vec![Block::para(fill), Block::para(a), next];
                assert_eq!(
                    eng.layout(&doc).pages.len(),
                    if contextual { 1 } else { 2 },
                    "{mode} {table} {contextual}"
                );
            }
        }
    }
}
