//! A list level that isn't defined has an empty number whose tab still counts, unless the first line
//! isn't indented on its own (measured in Word).

use std::sync::Arc;

use quire_layout::*;
use quire_model::numbering::*;
use quire_model::*;

#[test]
fn an_undefined_level_still_has_its_tab() {
    let text_x = |left: i32, first: i32| {
        let mut p = Paragraph::new("text", Arc::default());
        p.props.numbering = Some(Some(NumRef { num_id: 1, level: 0 }));
        (p.props.indent_left, p.props.indent_first) = (Some(left), Some(first));
        let abstracts = vec![AbstractNum { id: 1, levels: Vec::new(), multi_level_type: None, style_link: None, num_style_link: None, source_xml: None }];
        let numbering = Numbering { abstracts, nums: vec![Num { id: 1, abstract_id: 1, overrides: Vec::new() }], ..Default::default() };
        let d = Document { body: vec![Block::para(p)], numbering: Arc::new(numbering), ..Default::default() };
        let l = Engine::new().layout(&d);
        let Item::Para(p) = &l.pages[0].items[0] else { panic!("expected a paragraph") };
        p.layout.lines[0].left
    };
    for (left, first, want) in [(0, 100, 36.0), (0, 720, 72.0), (1000, 100, 72.0), (1000, -100, 50.0), (2000, -1000, 100.0), (2000, 0, 100.0), (0, 0, 0.0)] {
        let x = text_x(left, first);
        assert!((x - want).abs() < 0.1, "{left} {first}: {x}, not {want}");
    }
}
