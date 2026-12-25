//! The space after that contextual spacing leaves out still takes from the next paragraph's space
//! before. Measured in Word.
use quire_layout::{DocLayout, Engine, Item};
use quire_model::*;
use std::sync::Arc;

fn layout(mode: u8, body: Vec<Block>) -> DocLayout {
    let mut d = Document { body, ..Default::default() };
    Arc::make_mut(&mut d.settings).compat_mode = mode;
    Engine::new().layout(&d)
}

/// How far below the first the paragraphs with an `r` are.
fn tops(l: &DocLayout) -> Vec<f32> {
    let para = |it: &Item| if let Item::Para(p) = it { p.layout.shaped.text.contains('r').then(|| p.oy + p.layout.lines[0].top + p.layout.lines[0].gap) } else { None };
    let tops: Vec<f32> = l.pages[0].items.iter().filter_map(para).collect();
    tops.iter().map(|t| (t - tops[0]).round()).collect()
}

/// A paragraph of a 12pt line with space before and after (points).
fn para(text: &str, before: i32, after: i32, contextual: bool) -> Paragraph {
    let mut p = Paragraph::new(text, Arc::default());
    p.props.line = Some(LineSpacing::Exact(240));
    (p.props.space_before, p.props.space_after) = (Some(before * 20), Some(after * 20));
    p.props.contextual_spacing = Some(contextual);
    p
}

#[test]
fn space_left_out_takes_from_the_space_before() {
    for mode in [11, 15] {
        for ((first, second), before, after, gap) in [((true, false), 6, 6, 0.0), ((true, false), 12, 6, 6.0), ((true, false), 6, 12, 0.0), ((false, true), 12, 6, 6.0), ((false, false), 6, 12, 12.0), ((true, true), 12, 6, 0.0)] {
            let l = layout(mode, vec![Block::para(para("r1", 0, after, first)), Block::para(para("r2", before, 0, second))]);
            assert_eq!(tops(&l), [0.0, 12.0 + gap], "{mode} {first} {second} {before} {after}");
        }
    }
}

#[test]
fn a_setting_keeps_contextual_spacing_out_of_tables() {
    for (mode, allow, second) in [(11, false, 12.0), (11, true, 18.0), (15, true, 12.0)] {
        let mut t = Table::new(1, 1, 5000, Arc::default());
        t.rows[0].cells[0].blocks = vec![Block::para(para("r1", 0, 6, true)), Block::para(para("r2", 6, 0, true))];
        let mut d = Document { body: vec![Block::Table(Arc::new(t))], ..Default::default() };
        let st = Arc::make_mut(&mut d.settings);
        (st.compat_mode, st.space_same_style_in_table, st.do_not_use_html_auto_spacing) = (mode, allow, false);
        assert_eq!(tops(&Engine::new().layout(&d)), [0.0, second], "{mode} {allow}");
    }
}

#[test]
fn auto_spacing_turned_off_leaves_the_lengths_given() {
    for (off, gap) in [(false, 14.0), (true, 11.0)] {
        let (mut a, mut b) = (para("r1", 0, 5, false), para("r2", 6, 0, false));
        (a.props.after_auto, b.props.before_auto) = (Some(true), Some(true));
        let mut d = Document { body: vec![Block::para(a), Block::para(b)], ..Default::default() };
        Arc::make_mut(&mut d.settings).do_not_use_html_auto_spacing = off;
        assert_eq!(tops(&Engine::new().layout(&d)), [0.0, 12.0 + gap], "{off}");
    }
}
