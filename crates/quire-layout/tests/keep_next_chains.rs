//! Paragraphs kept with the next one move on together, whatever the Word version, unless one of
//! them can split or has a page break; more than fit a page start on a new one. Measured in Word.
use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

fn para(text: &str, lines: usize, keep_next: bool) -> Paragraph {
    let mut p = Paragraph::new(&vec![text; lines].join(&LINE_BREAK.to_string()), Arc::default());
    p.props.line = Some(LineSpacing::Exact(200));
    p.props.widow_control = Some(true);
    p.props.keep_next = Some(keep_next);
    p
}

/// How many lines there are on each page, when `paras` start `gap` points over the bottom.
fn lines(compat: u8, gap: i32, paras: Vec<Paragraph>) -> Vec<usize> {
    let mut d = Document::default();
    Arc::make_mut(&mut d.settings).compat_mode = compat;
    let s = &d.final_section;
    let mut filler = para("filler", 1, false);
    filler.props.line = Some(LineSpacing::Exact(s.page_h - s.margin_top - s.margin_bottom - gap * 20));
    d.body = std::iter::once(filler).chain(paras).map(Block::para).collect();
    let l = Engine::new().layout(&d);
    let count = |i: &Item| if let Item::Para(p) = i { p.lines.len() } else { 0 };
    let mut n: Vec<usize> = l.pages.iter().map(|p| p.items.iter().map(count).sum()).collect();
    n[0] -= 1;
    n
}

#[test]
fn a_chain_moves_whole_in_any_version() {
    for compat in [12, 14, 15] {
        let chain = || vec![para("a", 1, true), para("b", 1, true), para("c", 1, true), para("d", 1, false)];
        assert_eq!(lines(compat, 35, chain()), [0, 4], "{compat}");
        assert_eq!(lines(compat, 40, chain()), [4], "{compat}");
    }
}

#[test]
fn a_chain_longer_than_a_page_starts_on_a_new_one_and_fills_it() {
    let page = lines(12, 0, (0..200).map(|_| para("a", 1, false)).collect())[1];
    for compat in [12, 15] {
        let chain = (0..page + 10).map(|_| para("a", 1, true)).chain([para("b", 1, false)]).collect();
        assert_eq!(lines(compat, 100, chain), [0, page, 11], "{compat}");
    }
}

#[test]
fn a_chain_holds_where_a_paragraph_splits_or_breaks_the_page() {
    for compat in [12, 15] {
        let long = || vec![para("a", 1, true), para("b", 5, true), para("c", 1, false)];
        assert_eq!(lines(compat, 25, long()), [0, 7], "{compat}");
        assert_eq!(lines(compat, 35, long()), [3, 4], "{compat}");
        // The long one fits, but not the one after it.
        assert_eq!(lines(compat, 65, long()), if compat < 15 { [0, 7] } else { [4, 3] }, "{compat}");
        assert_eq!(lines(compat, 70, long()), [7], "{compat}");
        let mut next = para("b", 1, true);
        next.props.page_break_before = Some(true);
        assert_eq!(lines(compat, 15, vec![para("a", 1, true), next, para("c", 1, false)]), [1, 2], "{compat}");
    }
}
