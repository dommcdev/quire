//! Columns against Word's PDFs: balancing, breaks at a paragraph's end, text going on into a
//! column of another width, and the lines between columns. Exact line heights (17 pt), so the
//! numbers don't depend on the fonts here.

use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

fn para(text: &str, before: i32, after: i32) -> Paragraph {
    let props = ParaProps { space_before: Some(before), space_after: Some(after), line: Some(LineSpacing::Exact(340)), ..Default::default() };
    Paragraph { props, ..Paragraph::new(text, Arc::default()) }
}

fn section(columns: u16, start: SectionStart) -> Section {
    Section { page_w: 12240, page_h: 15840, margin_left: 1440, margin_right: 1440, margin_top: 1440, margin_bottom: 1440, columns, column_space: 720, start, ..Default::default() }
}

fn layout(paras: Vec<Paragraph>, last: Section, mode: u8) -> DocLayout {
    let mut d = Document::default();
    d.body = paras.into_iter().map(Block::para).collect();
    d.final_section = Arc::new(last);
    Arc::make_mut(&mut d.settings).compat_mode = mode as _;
    Engine::new().layout(&d)
}

/// Where each text is: page, column (0 or 1) and points below the top margin.
fn places(l: &DocLayout, texts: &[&str]) -> Vec<(usize, usize, f32)> {
    let find = |t: &str| {
        l.pages.iter().enumerate().find_map(|(pg, page)| {
            page.items.iter().find_map(|i| match i {
                Item::Para(p) => p.lines.clone().find_map(|k| {
                    let line = &p.layout.lines[k as usize];
                    let s = &p.layout.shaped.text[line.bytes.start as usize..line.bytes.end as usize];
                    (s.trim_matches([PAGE_BREAK, COLUMN_BREAK]) == t).then_some((pg, usize::from(p.x > 200.0), (p.oy + line.top - 72.0).round()))
                }),
                _ => None,
            })
        })
    };
    texts.iter().map(|t| find(t).unwrap_or_else(|| panic!("no {t}"))).collect()
}

fn balanced(mut paras: Vec<Paragraph>, mode: u8) -> DocLayout {
    paras.last_mut().unwrap().section = Some(Arc::new(section(2, SectionStart::NextPage)));
    paras.push(para("Next", 0, 0));
    layout(paras, section(1, SectionStart::Continuous), mode)
}

#[test]
fn text_after_balanced_columns_clears_every_columns_space_after() {
    // The first column holds two paragraphs and their 10 pt after, the second one.
    let l = balanced(vec![para("A", 0, 200), para("B", 0, 200), para("C", 0, 200)], 15);
    assert_eq!(places(&l, &["A", "B", "C", "Next"]), [(0, 0, 0.0), (0, 0, 27.0), (0, 1, 0.0), (0, 0, 54.0)]);
}

#[test]
fn space_before_dropped_at_a_column_top_counts_when_balancing_before_word_2013() {
    let doc = |mode| balanced(vec![para("A", 200, 0), para("B", 200, 0), para("C", 200, 0)], mode);
    assert_eq!(places(&doc(14), &["A", "B", "C", "Next"]), [(0, 0, 10.0), (0, 0, 37.0), (0, 1, 0.0), (0, 0, 54.0)]);
    assert_eq!(places(&doc(15), &["A", "B", "C", "Next"]), [(0, 0, 10.0), (0, 1, 0.0), (0, 1, 27.0), (0, 0, 44.0)]);
}

#[test]
fn a_column_break_leaves_its_paragraph_mark_in_the_next_column() {
    for mode in [14, 15] {
        let l = layout(vec![para(&format!("A{COLUMN_BREAK}"), 0, 100), para("B", 300, 0)], section(2, SectionStart::NextPage), mode);
        // The mark's line, then the larger of the spaces.
        assert_eq!(places(&l, &["A", "B"]), [(0, 0, 0.0), (0, 1, 32.0)]);
    }
}

#[test]
fn a_page_break_ending_the_document_starts_no_page() {
    for mode in [14, 15] {
        let l = layout(vec![para("A", 0, 0), para(&format!("B{PAGE_BREAK}"), 0, 0)], section(1, SectionStart::NextPage), mode);
        assert_eq!(l.pages.len(), 1);
    }
}

#[test]
fn a_box_goes_on_past_a_page_break() {
    let line = Border { style: BorderStyle::Single, size: 24, space: 1, color: Color::Auto };
    let boxed = |text: &str| {
        let mut p = para(text, 300, 100);
        p.props.borders = Some(Borders { top: Some(line), bottom: Some(line), left: Some(line), right: Some(line), ..Default::default() });
        p
    };
    let l = layout(vec![boxed(&format!("A{PAGE_BREAK}")), boxed("B")], section(1, SectionStart::NextPage), 15);
    // B's text starts at the margin, with no room for a top line, and the box's sides run up over
    // the space before (15 pt, less A's 5 pt after).
    assert_eq!(places(&l, &["B"]), [(1, 0, 0.0)]);
    let top = l.pages[1].items.iter().filter_map(|i| if let Item::Line { y, .. } = i { Some(*y) } else { None }).fold(f32::MAX, f32::min);
    assert!((top - 62.0).abs() < 0.1, "{top}");
}

#[test]
fn text_is_broken_again_in_a_wider_column() {
    let mut s = section(2, SectionStart::NextPage);
    s.column_widths = vec![(2640, 720), (6000, 0)];
    let l = layout(vec![para(&"some words ".repeat(400), 0, 0)], s, 15);
    let widest = l.pages[0].items.iter().filter_map(|i| match i {
        Item::Para(p) if p.x > 200.0 => Some(p.lines.clone().map(|k| p.layout.lines[k as usize].right).fold(0.0, f32::max)),
        _ => None,
    });
    let widest = widest.fold(0.0, f32::max);
    assert!((250.0..=300.1).contains(&widest), "{widest}");
}

#[test]
fn lines_separate_only_columns_with_text() {
    let mut s = section(3, SectionStart::NextPage);
    s.column_sep = true;
    let lines = |text: &str| layout(vec![para(text, 0, 0)], s.clone(), 15).pages[0].items.iter().filter(|i| matches!(i, Item::Line { .. })).count();
    assert_eq!(lines("A"), 0);
    assert_eq!(lines(&format!("A{COLUMN_BREAK}B")), 1);
}

#[test]
fn spacing_consolidates_across_breaks_into_and_out_of_columns() {
    for mode in [14, 15] {
        let mut head = para("Head", 0, 200);
        head.section = Some(Arc::new(section(1, SectionStart::NextPage)));
        let mut last = para("C", 300, 100);
        last.section = Some(Arc::new(section(2, SectionStart::Continuous)));
        let l = layout(vec![head, para("A", 300, 100), para("B", 300, 100), last, para("Next", 300, 100)], section(1, SectionStart::Continuous), mode);
        // A starts 15 pt below Head, C keeps its 15 pt less B's 5 pt below the columns' top (at 27),
        // and Next is 15 pt below the first column's text.
        assert_eq!(places(&l, &["Head", "A", "B", "C", "Next"]), [(0, 0, 0.0), (0, 0, 32.0), (0, 0, 64.0), (0, 1, 37.0), (0, 0, 96.0)]);
    }
}

#[test]
fn an_empty_section_mark_takes_no_line_before_a_continuous_break() {
    for (mode, columns) in [(14, 1), (15, 1), (14, 2), (15, 2)] {
        let mut mark = para("", 0, 100);
        mark.section = Some(Arc::new(section(1, SectionStart::NextPage)));
        let l = layout(vec![para("Head", 0, 0), mark, para("A", 300, 0)], section(columns, SectionStart::Continuous), mode);
        // The mark's 5 pt after only takes from A's 15 pt before.
        assert_eq!(places(&l, &["Head", "A"]), [(0, 0, 0.0), (0, 0, 27.0)], "mode {mode}, {columns} columns");
    }
}
