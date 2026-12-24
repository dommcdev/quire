//! Before Word 2013 a table starts a cell's margin before the text's, but at it when its own indent
//! is no length (measured in Word).
use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

fn text_x(mode: u16, indent: Option<i32>, no_indent: bool) -> f32 {
    let mut d = Document::default();
    Arc::make_mut(&mut d.settings).compat_mode = mode as _;
    let mut t = Table::new(1, 1, 6000, Arc::default());
    t.props.borders = None;
    (t.props.indent, t.props.no_indent) = (indent, no_indent);
    t.props.cell_margins = Margins { left: Some(400), right: Some(400), ..Default::default() };
    t.rows[0].cells[0].blocks = vec![Block::para(Paragraph::new("x", Arc::default()))];
    d.body = vec![Block::Table(Arc::new(t)), Block::para(Paragraph::default())];
    let l = Engine::new().layout(&d);
    l.pages[0].items.iter().find_map(|i| if let Item::Para(p) = i { Some(p.x) } else { None }).unwrap() - d.final_section.margin_left as f32 / 20.0
}

#[test]
fn a_table_without_an_indent_starts_at_the_margin() {
    for (mode, indent, no_indent, word) in [(14, Some(0), false, 0.0), (14, None, true, 20.0), (15, Some(0), false, 20.0), (15, None, true, 20.0)] {
        let x = text_x(mode, indent, no_indent);
        assert!((x - word).abs() < 0.6, "{mode} {indent:?}: {x} for {word}");
    }
}
