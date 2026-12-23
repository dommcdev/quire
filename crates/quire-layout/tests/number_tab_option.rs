//! `w:doNotUseIndentAsNumberingTabStop`, measured in Word with 12 pt Arial.
use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

/// Where the text after the number "1" starts, hanging by `left` twips.
fn text_x(left: i32, tab: Option<i32>, mode: u8) -> f32 {
    let mut doc = Document::default();
    let num = Arc::make_mut(&mut doc.numbering).add_list(ListKind::Numbered);
    let arial = Arc::new(CharProps { fonts: Fonts::all("Arial"), size: Some(24), ..Default::default() });
    let mut p = Paragraph::new("x", arial.clone());
    p.mark = arial;
    p.props.numbering = Some(Some(NumRef { num_id: num, level: 0 }));
    p.props.indent_left = Some(left);
    p.props.indent_first = Some(-left);
    p.props.tabs = tab.map(|pos| vec![TabStop { pos, align: TabAlign::Left, leader: TabLeader::None }].into());
    doc.body = vec![Block::para(p)];
    let s = Arc::make_mut(&mut doc.settings);
    // (A file without a mode counts as an old one.)
    (s.compat_mode, s.no_compat_mode, s.no_indent_number_tab) = (if mode == 0 { 15 } else { mode }, mode == 0, true);
    let l = Engine::new().layout(&doc);
    let p = l.pages[0].items.iter().find_map(|i| if let Item::Para(p) = i { Some(p) } else { None }).unwrap();
    p.layout.frags[0].x
}

#[test]
fn default_stops_before_the_indent_win() {
    for (left, tab, old, new) in [(851, None, 36.0, 42.55), (1500, None, 36.0, 75.0), (400, None, 20.0, 20.0), (851, Some(2000), 100.0, 42.55), (1500, Some(900), 45.0, 45.0)] {
        for (mode, want) in [(0, old), (14, old), (15, new)] {
            let x = text_x(left, tab, mode);
            assert!((x - want).abs() < 0.1, "{left} {tab:?} mode {mode}: {x} instead of {want}");
        }
    }
}
