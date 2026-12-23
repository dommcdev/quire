//! `balanceSingleByteDoubleByteWidth`: letter spacing counts twice for full-width letters, and for
//! the characters a first-line indent is measured in. Measured in Word.
use quire_layout::{Engine, Item, LineBox};
use quire_model::*;
use std::sync::Arc;

fn line(balance: bool, text: &str, first_chars: Option<i32>) -> LineBox {
    let run = CharProps { size: Some(20), spacing: Some(40), ..Default::default() };
    let mut p = Paragraph::new(text, Arc::new(run));
    p.props.indent_first_chars = first_chars;
    let mut d = Document { body: vec![Block::para(p)], ..Default::default() };
    Arc::make_mut(&mut d.settings).balance_double_byte = balance;
    let l = Engine::new().layout(&d);
    l.pages[0].items.iter().find_map(|i| if let Item::Para(p) = i { Some(p.layout.lines[0].clone()) } else { None }).unwrap()
}

#[test]
fn letter_spacing_counts_twice_for_full_width_letters() {
    let width = |balance: bool, text: &str| {
        let l = line(balance, text, None);
        l.right - l.left
    };
    assert!((width(true, "漢漢漢漢") - width(false, "漢漢漢漢") - 8.0).abs() < 0.1);
    assert!((width(true, "nnnn") - width(false, "nnnn")).abs() < 0.01);
}

#[test]
fn it_counts_twice_in_indents_in_characters() {
    assert!((line(false, "nnnn", Some(200)).left - 24.0).abs() < 0.1);
    assert!((line(true, "nnnn", Some(200)).left - 28.0).abs() < 0.1);
}
