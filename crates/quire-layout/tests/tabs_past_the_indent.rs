//! Tab stops past the paragraph's right indent, measured in Word with 12 pt Arial.
use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

/// The lines, and where the last word starts, in a column 468 pt wide with an indent of 36 pt.
fn last(text: &str, stops: &[i32], align: TabAlign, mode: u8) -> (usize, f32) {
    let mut p = Paragraph::new(text, Arc::new(CharProps { fonts: Fonts::all("Arial"), size: Some(24), ..Default::default() }));
    p.props.tabs = Some(stops.iter().map(|&pos| TabStop { pos, align, leader: TabLeader::None }).collect::<Vec<_>>().into());
    p.props.indent_right = Some(720);
    let mut doc = Document { body: vec![Block::para(p)], ..Default::default() };
    Arc::make_mut(&mut doc.settings).compat_mode = mode;
    let s = Arc::make_mut(&mut doc.final_section);
    (s.page_w, s.margin_left, s.margin_right) = (12240, 1440, 1440);
    let l = Engine::new().layout(&doc);
    let p = l.pages[0].items.iter().find_map(|i| if let Item::Para(p) = i { Some(p) } else { None }).unwrap();
    (p.layout.lines.len(), p.layout.frags.last().unwrap().x)
}

#[track_caller]
fn near((lines, x): (usize, f32), want: (usize, f32)) {
    assert!(lines == want.0 && (x - want.1).abs() < 0.6, "{lines} lines, {x} instead of {want:?}");
}

#[test]
fn a_stop_up_to_the_margin_has_the_line_reach_it() {
    use TabAlign::*;
    // (The text is 16.7 pt wide, 10 pt of it from the point on.)
    for (align, pos, x) in [(Right, 8640, 415.3), (Right, 9000, 433.3), (Right, 9360, 451.3), (Center, 8640, 423.7), (Center, 9360, 451.3), (Decimal, 8640, 425.3), (Decimal, 9360, 451.3), (Left, 9000, 450.0)] {
        near(last("\t1.5", &[pos], align, 15), (1, x));
    }
    // Past the margin text ends at the indent.
    for align in [Right, Center, Decimal] {
        near(last("\t1.5", &[9720], align, 15), (1, 415.3));
        near(last("\t1.5", &[8500], align, 15), (1, if align == Right { 408.3 } else { 415.3 }));
    }
    // The next stop is there, too.
    near(last("a\tb\tc", &[9000, 9360], Right, 15), (1, 462.0));
    near(last("a\tb\tc", &[9360], Right, 15), (2, 462.0));
}

#[test]
fn before_word_2013_a_stop_past_the_margin_counts() {
    near(last("\t1.5", &[9720], TabAlign::Right, 14), (1, 469.3));
    near(last("\t1.5", &[8500], TabAlign::Decimal, 14), (1, 415.3));
}

#[test]
fn a_centred_line_that_runs_on_stays_in_place() {
    let arial = Arc::new(CharProps { fonts: Fonts::all("Arial"), size: Some(24), ..Default::default() });
    let mut p = Paragraph::new("a\t1", arial);
    p.props.tabs = Some(vec![TabStop { pos: 9360, align: TabAlign::Right, leader: TabLeader::None }].into());
    p.props.align = Some(Align::Center);
    let mut doc = Document { body: vec![Block::para(p)], ..Default::default() };
    Arc::make_mut(&mut doc.settings).compat_mode = 14;
    let s = Arc::make_mut(&mut doc.final_section);
    (s.page_w, s.margin_left, s.margin_right) = (12240, 1440, 1440);
    let l = Engine::new().layout(&doc);
    let p = l.pages[0].items.iter().find_map(|i| if let Item::Para(p) = i { Some(p) } else { None }).unwrap();
    let x: Vec<f32> = p.layout.frags.iter().map(|f| f.x).collect();
    assert!(x[0].abs() < 0.6 && (x.last().unwrap() - 461.3).abs() < 0.6, "{x:?}");
}
