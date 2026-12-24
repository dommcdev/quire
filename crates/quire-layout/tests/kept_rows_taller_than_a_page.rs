//! Rows whose first paragraph is kept with the next move on when they don't fit, however tall they
//! are; what's kept together in a row and is taller than a page fills it (measured in Word).
use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

fn line(text: String, keep: bool) -> Block {
    let mut p = Paragraph::new(&text, Arc::default());
    p.props.line = Some(LineSpacing::Exact(600));
    p.props.space_after = Some(0);
    p.props.widow_control = Some(false);
    p.props.keep_next = Some(keep);
    Block::para(p)
}

/// The first and last texts of each page of ten lines (of 21 that fit a page) and a table of `rows`,
/// each with some paragraphs kept with the next and some after them that aren't.
fn pages(mode: u16, rows: &[(usize, usize)], header: bool) -> Vec<String> {
    let mut d = Document::default();
    let settings = Arc::make_mut(&mut d.settings);
    settings.compat_mode = mode as _;
    let mut t = Table::new(rows.len(), 1, 6000, Arc::default());
    t.props.borders = None;
    for (i, (r, &(kept, free))) in t.rows.iter_mut().zip(rows).enumerate() {
        r.props.header = header && i == 0;
        r.cells[0].props.margins = Margins { top: Some(0), bottom: Some(0), ..Default::default() };
        r.cells[0].blocks = (0..kept + free).map(|k| line(format!("{i}.{k}"), k < kept)).collect();
    }
    d.body = (0..10).map(|i| line(format!("b{i}"), false)).collect();
    d.body.push(Block::Table(Arc::new(t)));
    d.body.push(line("end".into(), false));
    let text = |i: &Item| if let Item::Para(p) = i { Some(p.layout.shaped.text.to_string()) } else { None };
    Engine::new().layout(&d).pages.iter().map(|p| {
        let all: Vec<String> = p.items.iter().filter_map(text).collect();
        format!("{}-{}", all.first().map_or("", |s| s), all.last().map_or("", |s| s))
    }).collect()
}

#[test]
fn a_tall_kept_row_starts_its_own_page() {
    for mode in [14, 15] {
        assert_eq!(pages(mode, &[(30, 0)], false), ["b0-b9", "0.0-0.20", "0.21-end"]);
        assert_eq!(pages(mode, &[(1, 30)], false), ["b0-b9", "0.0-0.20", "0.21-end"]);
        assert_eq!(pages(mode, &[(0, 30)], false), ["b0-0.10", "0.11-end"]);
    }
}

#[test]
fn rows_kept_together_move_once_before_word_2013() {
    assert_eq!(pages(14, &[(1, 0), (30, 0)], false), ["b0-b9", "0.0-1.19", "1.20-end"]);
    assert_eq!(pages(15, &[(1, 0), (30, 0)], false), ["b0-b9", "0.0-0.0", "1.0-1.20", "1.21-end"]);
}

#[test]
fn headers_go_with_a_kept_row_from_word_2013_on() {
    assert_eq!(pages(14, &[(0, 1), (30, 0)], true), ["b0-0.0", "0.0-1.19", "0.0-end"]);
    assert_eq!(pages(15, &[(0, 1), (30, 0)], true), ["b0-b9", "0.0-0.0", "1.0-1.20", "0.0-end"]);
}
