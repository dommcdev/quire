//! Header markers from Word mode 15 on a 12,960-twip text area.
use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

fn pages(
    header: i32,
    lines: usize,
    following: usize,
    keep_next: bool,
    keep_lines: bool,
    cant_split: bool,
) -> Vec<String> {
    let mut doc = Document::default();
    Arc::make_mut(&mut doc.settings).compat_mode = 15;
    let section = Arc::make_mut(&mut doc.final_section);
    section.page_h = 12_960 + section.margin_top + section.margin_bottom;
    let para = |tag: &str, count, height| {
        let mut p = Paragraph::new(
            &vec![tag; count].join(&LINE_BREAK.to_string()),
            Arc::default(),
        );
        p.props.line = Some(LineSpacing::Exact(height));
        p.props.space_before = Some(0);
        p.props.space_after = Some(0);
        p.props.widow_control = Some(true);
        p.props.keep_next = Some(tag == "A" && keep_next);
        p.props.keep_lines = Some(tag == "A" && keep_lines);
        Block::para(p)
    };
    let mut t = Table::new(3, 1, 7200, Arc::default());
    t.props.borders = None;
    t.rows[0].props.header = true;
    for (r, tag, height) in [(0, "H", header), (1, "F", 4000)] {
        t.rows[r].props.height = Some((height, HeightRule::Exact));
        t.rows[r].cells[0].blocks = vec![para(tag, 1, 280)];
    }
    t.rows[2].props.cant_split = cant_split;
    let cell = &mut t.rows[2].cells[0];
    cell.blocks = vec![para("A", lines, 800)];
    if following > 0 {
        cell.blocks.push(para("B", following, 800));
    }
    doc.body = vec![Block::Table(Arc::new(t)), para("E", 1, 300)];
    Engine::new()
        .layout(&doc)
        .pages
        .iter()
        .map(|page| {
            page.items
                .iter()
                .filter_map(|item| match item {
                    Item::Para(p) => p.layout.shaped.text.chars().next(),
                    _ => None,
                })
                .collect()
        })
        .collect()
}

#[test]
fn repeated_header_must_fit_with_the_rest_of_a_kept_row() {
    // Sixteen lines fit without a header. The last fourteen leave exactly 1,760 twips.
    for (next, lines, whole) in [
        (true, false, false),
        (false, true, false),
        (false, false, true),
    ] {
        assert_eq!(
            pages(1760, 30, 0, next, lines, whole),
            ["HF", "A", "HA", "E"]
        );
        assert_eq!(
            pages(1761, 30, 0, next, lines, whole),
            ["HF", "A", "A", "E"]
        );
    }
}

#[test]
fn header_returns_after_the_kept_paragraph() {
    // Word allows the break between A and B once the row has to split.
    assert_eq!(pages(2400, 16, 11, true, false, false), ["HF", "A", "HBE"]);
}
