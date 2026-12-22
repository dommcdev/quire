//! The empty paragraph a cell has to end with after a nested table takes no room, whatever its font
//! and spacing; one with a space in it, or a second one, does (measured in Word).

use std::sync::Arc;

use quire_layout::{Engine, Item};
use quire_model::*;

fn para(text: &str, size: u16) -> Block {
    let props = Arc::new(CharProps { size: Some(size), ..Default::default() });
    let mut p = Paragraph::new(text, props);
    (p.props.space_before, p.props.space_after) = (Some(200), Some(300));
    Block::para(p)
}

/// How far down the page the text after the table starts, with `end` after the table nested in it.
fn after(end: &[Block]) -> f32 {
    let mut inner = Table::new(1, 1, 3000, Arc::default());
    inner.rows[0].cells[0].blocks = vec![para("Inner", 40)];
    let mut outer = Table::new(1, 1, 5000, Arc::default());
    outer.rows[0].cells[0].blocks = [&[Block::Table(Arc::new(inner))], end].concat();
    let mut doc = Document::default();
    doc.body = vec![Block::Table(Arc::new(outer)), para("Next", 40)];
    let l = Engine::new().layout(&doc);
    l.pages[0].items.iter().filter_map(|i| if let Item::Para(p) = i { Some(p.top()) } else { None }).fold(0.0, f32::max)
}

#[test]
fn empty_paragraph_after_a_nested_table_takes_no_room() {
    let none = after(&[]);
    assert!((after(&[para("", 40)]) - none).abs() < 0.01);
    assert!((after(&[para("", 72)]) - none).abs() < 0.01);
    assert!(after(&[para(" ", 40)]) > none + 20.0);
    assert!(after(&[para("", 40), para("", 40)]) > none + 20.0);
}
