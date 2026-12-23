//! Tabs at the right edge, and leaders' places, measured in Word with 12 pt Arial.

use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

/// Lays `text` out with one stop, in a column 252 pt wide from `left` twips on the page.
fn layout(text: &str, pos: i32, align: TabAlign, mode: u8, left: i32) -> ParaPlace {
    let mut p = Paragraph::new(text, Arc::new(CharProps { fonts: Fonts::all("Arial"), size: Some(24), ..Default::default() }));
    p.props.tabs = Some(vec![TabStop { pos, align, leader: TabLeader::Dot }].into());
    let mut doc = Document { body: vec![Block::para(p)], ..Default::default() };
    Arc::make_mut(&mut doc.settings).compat_mode = mode;
    let s = Arc::make_mut(&mut doc.final_section);
    (s.page_w, s.margin_left, s.margin_right) = (15840, left, 15840 - 5040 - left);
    let l = Engine::new().layout(&doc);
    l.pages[0].items.iter().find_map(|i| if let Item::Para(p) = i { Some(p.clone()) } else { None }).unwrap()
}

/// The lines, and where the last word starts on the page.
fn last(text: &str, pos: i32, align: TabAlign, mode: u8) -> (usize, f32) {
    let p = layout(text, pos, align, mode, 1440);
    (p.layout.lines.len(), p.x + p.layout.frags.last().unwrap().x)
}

#[track_caller]
fn near((lines, x): (usize, f32), want: (usize, f32)) {
    assert!(lines == want.0 && (x - want.1).abs() < 0.6, "{lines} lines, {x} instead of {want:?}");
}

#[test]
fn an_old_line_past_the_edge_runs_on() {
    let words = "word ".repeat(9);
    for (pos, at, next) in [(5040, 324.0, 360.0), (6000, 372.0, 396.0)] {
        near(last("A\tcode", pos, TabAlign::Left, 14), (1, at));
        near(last(&format!("A\t{}", words.trim()), pos, TabAlign::Left, 14), (1, at));
        near(last("A\t\tcode", pos, TabAlign::Left, 14), (1, next));
        near(last("A\t\tcode", pos, TabAlign::Right, 14), (1, next));
    }
    // Not before the edge, nor in Word 2013 mode.
    assert_eq!(last("A\t\tcode", 5000, TabAlign::Right, 14).0, 2);
    assert_eq!(last("A\t\tcode", 5040, TabAlign::Right, 15).0, 2);
    // There, a centred stop past the edge ends its text at the edge.
    near(last("A\tcode", 6000, TabAlign::Center, 15), (1, 298.0));
}

#[test]
fn a_right_tab_goes_when_its_text_is_too_long_for_the_stop() {
    near(last("A\tword word word word", 3000, TabAlign::Right, 15), (1, 108.0));
    // (Right after the "A".)
    near(last("A\tword word word word word", 3000, TabAlign::Right, 15), (1, 80.0));
}

#[test]
fn leaders_keep_to_a_grid_from_the_page_edge() {
    // A dot of 3.334 pt takes 3.36 pt, 28 dots of 600 to the inch.
    for (left, first) in [(1440, 80.64), (1701, 94.08), (1013, 60.48)] {
        let mut p = layout("A\t9", 5000, TabAlign::Right, 15, left);
        let (x, dots, extra) = p.layout.leaders[0].on_page(p.x);
        assert!((p.x + x - first).abs() < 0.05, "{} instead of {first}", p.x + x);
        assert!((extra - 0.026).abs() < 0.005, "{extra}");
        // (Up to the 9: 250 pt less the two characters.)
        let end = p.x + 250.0 - 6.67;
        let past = p.x + x + dots.len() as f32 * 3.36;
        assert!(past <= end + 0.13 && past + 3.36 > end, "{past} for {end}");
        p.x += 1.0;
        let moved = p.layout.leaders[0].on_page(p.x).0 + p.x;
        assert!((moved / 3.36 - (moved / 3.36).round()).abs() < 0.01);
    }
}
