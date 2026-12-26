//! Lines left in the first column in Word PDFs, including the kept heading.
use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

fn first_column(mode: u8, room: i32, lines: usize, widow: bool, together: bool) -> usize {
    let mut d = Document::default();
    Arc::make_mut(&mut d.settings).compat_mode = mode;
    let s = Arc::make_mut(&mut d.final_section);
    s.columns = 2;
    s.page_h = 6480;
    s.margin_top = 1440;
    s.margin_bottom = 1440;
    let para = |text: &str, h| {
        let mut p = Paragraph::new(text, Arc::default());
        p.props.line = Some(LineSpacing::Exact(h));
        p
    };
    let mut heading = para("Head", 300);
    heading.props.keep_next = Some(true);
    let text = vec!["Line"; lines].join(&LINE_BREAK.to_string());
    let mut body = para(&format!("{text}{COLUMN_BREAK}Tail"), 300);
    body.props.widow_control = Some(widow);
    body.props.keep_lines = Some(together);
    d.body = [para("Label", 240), para("Fill", 3360 - room), heading, body]
        .into_iter()
        .map(Block::para)
        .collect();
    let l = Engine::new().layout(&d);
    l.pages[0]
        .items
        .iter()
        .map(|it| match it {
            Item::Para(p) if p.x < 200.0 => p.lines.len(),
            _ => 0,
        })
        .sum::<usize>()
        - 2
}

#[test]
fn heading_needs_only_the_first_placeable_lines_before_a_column_break() {
    for mode in [11, 14, 15] {
        for delta in [-1, 0, 1] {
            assert_eq!(
                first_column(mode, 600 + delta, 3, false, false),
                if delta < 0 { 0 } else { 2 }
            );
            assert_eq!(first_column(mode, 600 + delta, 3, false, true), 0);
            assert_eq!(
                first_column(mode, 900 + delta, 3, true, false),
                if delta < 0 || mode == 15 { 0 } else { 3 }
            );
            assert_eq!(
                first_column(mode, 1200 + delta, 4, true, false),
                if delta < 0 || mode == 15 { 3 } else { 4 }
            );
        }
    }
}

#[test]
fn exact_lines_round_before_the_keep_fit_check() {
    // Word: 4241 + 272 + 287 nominally fills the 4800 remaining twips,
    // but the three rounded line heights total 240 + 1/4096 pt.
    for fill in [4240, 4241, 4242] {
        let mut d = Document::default();
        d.body.clear();
        let s = Arc::make_mut(&mut d.final_section);
        s.columns = 2;
        s.page_h = 7920;
        s.margin_top = 1440;
        s.margin_bottom = 1440;
        let body = format!("A{LINE_BREAK}B{LINE_BREAK}C{COLUMN_BREAK}Tail");
        for (text, h) in [
            ("Label", 240),
            ("Fill", fill),
            ("Head", 272),
            (body.as_str(), 287),
        ] {
            let mut p = Paragraph::new(text, Arc::default());
            p.props.keep_next = Some(text == "Head");
            p.props.widow_control = Some(false);
            p.props.line = Some(LineSpacing::Exact(h));
            d.body.push(Block::para(p));
        }
        let l = Engine::new().layout(&d);
        let head = l.pages[0]
            .items
            .iter()
            .find_map(|it| match it {
                Item::Para(p) if p.layout.shaped.text == "Head" => Some(p.x),
                _ => None,
            })
            .unwrap();
        assert_eq!(head < 200.0, fill == 4240);
    }
}
