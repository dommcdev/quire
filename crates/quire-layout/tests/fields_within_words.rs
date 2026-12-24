//! A field is part of the word it's in: lines don't break around it, and columns are wide enough for
//! the whole word, as with the number of an equation, `(2.1)` (measured in Word).
use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

/// The lines of `text` in a column `width` points wide, with a field showing `result` at each `#`.
fn lines(text: &str, result: &str, width: f32) -> Vec<String> {
    let mut p = Paragraph::new(&text.replace('#', ""), Arc::default());
    for (k, (at, _)) in text.match_indices('#').enumerate() {
        let field = Field { kind: FieldKind::Other, instr: "DOCPROPERTY X".into(), result: result.into(), form: None };
        // (Each object before it is three bytes, not one.)
        p.insert_object(at + 2 * k, Inline::Field(field), &Arc::default());
    }
    p.props.indent_right = Some(((468.0 - width) * 20.0) as i32);
    let shown = p.text.clone();
    let doc = Document { body: vec![Block::para(p)], ..Default::default() };
    let out = Engine::new().layout(&doc);
    let l = out.pages[0].items.iter().find_map(|i| if let Item::Para(p) = i { Some(p.layout.clone()) } else { None }).unwrap();
    let cl = &l.shaped.clusters;
    let part = |r: std::ops::Range<u32>| shown[cl[r.start as usize].start as usize..cl[r.end as usize - 1].end as usize].replace('\u{FFFC}', "#").trim().to_owned();
    l.lines.iter().map(|l| part(l.clusters.clone())).collect()
}

#[test]
fn a_word_with_fields_stays_whole() {
    assert_eq!(lines("aaaaaa (#.#)", "12", 50.0), ["aaaaaa", "(#.#)"]);
    assert_eq!(lines("aaaaaa b#", "12", 40.0), ["aaaaaa", "b#"]);
}

#[test]
fn lines_break_where_the_text_of_a_field_lets_them() {
    assert_eq!(lines("aaaaaa #", "123", 40.0), ["aaaaaa", "#"]);
    assert_eq!(lines("aaaa#bbb", "x-", 40.0), ["aaaa#", "bbb"]);
}
