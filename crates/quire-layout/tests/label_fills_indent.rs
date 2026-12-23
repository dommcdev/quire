use std::sync::Arc;

use quire_layout::*;
use quire_model::numbering::*;
use quire_model::*;

/// Where the text after the 18 pt label "1.1." starts, with these indents and custom stop.
fn text_x(left: i32, first: i32, stop: Option<i32>) -> f32 {
    let chars = Arc::new(CharProps { fonts: Fonts::all("Times New Roman"), size: Some(24), ..Default::default() });
    let mut p = Paragraph::new("text", chars.clone());
    p.mark = chars;
    p.props.numbering = Some(Some(NumRef { num_id: 1, level: 0 }));
    p.props.indent_left = Some(left);
    p.props.indent_first = Some(first);
    if let Some(pos) = stop {
        p.props.tabs = Some([TabStop { pos, align: TabAlign::Left, leader: TabLeader::None }].into());
    }
    let numbering = Numbering {
        abstracts: vec![AbstractNum { id: 1, levels: vec![Level::new(0, NumFormat::None, "1.1.", 0, 0)], multi_level_type: None, style_link: None, num_style_link: None, source_xml: None }],
        nums: vec![Num { id: 1, abstract_id: 1, overrides: Vec::new() }],
        ..Default::default()
    };
    let d = Document { body: vec![Block::para(p)], numbering: Arc::new(numbering), ..Default::default() };
    let l = Engine::new().layout(&d);
    let Item::Para(p) = &l.pages[0].items[0] else { panic!("expected a paragraph") };
    p.layout.lines[0].left
}

/// Measured in Word: text stays at an indent or custom stop its label exactly reaches, but goes
/// past a default stop there.
#[test]
fn a_label_as_wide_as_its_hanging_indent_leaves_the_text_at_the_indent() {
    for (left, first, stop, want) in [(1440, -360, None, 72.0), (1440, -359, None, 108.0), (1440, -1440, Some(360), 18.0), (1440, -1440, Some(359), 72.0), (0, 360, None, 72.0)] {
        let x = text_x(left, first, stop);
        assert!((x - want).abs() < 0.1, "{left} {first} {stop:?}: {x}, not {want}");
    }
}
