//! A run of spaces with a no-break one in it doesn't break a line (measured in Word).
use std::sync::Arc;

use quire_layout::{Engine, Item};
use quire_model::*;

/// The lines of `text` in 10 pt Arial, 100 points wide.
fn lines(text: &str) -> Vec<String> {
    let mut p = Paragraph::new(text, Arc::new(CharProps { fonts: Fonts::all("Arial"), size: Some(20), ..Default::default() }));
    p.props.indent_right = Some(9360 - 2000);
    let doc = Document { body: vec![Block::para(p)], ..Default::default() };
    let out = Engine::new().layout(&doc);
    let para = out.pages[0].items.iter().find_map(|i| if let Item::Para(p) = i { Some(p.clone()) } else { None }).unwrap();
    para.layout.lines.iter().map(|l| para.layout.shaped.text[l.bytes.start as usize..l.bytes.end as usize].trim_matches(' ').to_string()).collect()
}

#[test]
fn spaces_beside_a_no_break_space_do_not_break() {
    assert_eq!(lines("X) ABCDEFGHIJKLMN"), ["X)", "ABCDEFGHIJKLMN"]);
    // The word is split instead.
    for text in ["X)\u{a0} ABCDEFGHIJKLMN", "X)\u{a0}  ABCDEFGHIJKLMN", "X) \u{a0}ABCDEFGHIJKLMN", "X) \u{a0} ABCDEFGHIJKLMN"] {
        let l = lines(text);
        assert!(l.len() == 2 && l[0].contains("ABCDEFGHIJ") && l[1].len() < 6, "{l:?}");
    }
    assert_eq!(lines("ABC DEFGH\u{a0} IJKLMNOPQ"), ["ABC", "DEFGH\u{a0} IJKLMNOPQ"]);
    assert_eq!(lines("ABC DEFGHIJ-\u{a0} KLMNO"), ["ABC", "DEFGHIJ-\u{a0} KLMNO"]);
}
