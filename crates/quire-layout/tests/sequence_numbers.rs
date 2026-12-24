//! `SEQ` fields count anew whatever number was saved. Measured in Word.
use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

fn para(style: Option<&str>, fields: &[(&str, bool)]) -> Paragraph {
    let mut p = Paragraph::new("", Arc::default());
    p.props.style = style.map(Into::into);
    for (instr, deleted) in fields {
        let rev = deleted.then(|| Arc::new(Revision { kind: RevKind::Delete, id: 1, author: "x".into(), date: None }));
        let field = Field { kind: FieldKind::Other, instr: format!("SEQ {instr}").into(), result: "old".into(), form: None };
        p.insert_object(p.len(), Inline::Field(field), &Arc::new(CharProps { rev, ..Default::default() }));
    }
    p
}

fn numbers(paras: Vec<Paragraph>) -> Vec<String> {
    let d = Document { body: paras.into_iter().map(Block::para).collect(), ..Default::default() };
    let l = Engine::new().layout(&d);
    l.pages[0].items.iter().filter_map(|i| if let Item::Para(p) = i { Some(p.layout.shaped.object_texts()) } else { None }).flatten().collect()
}

#[test]
fn saved_numbers_are_counted_anew() {
    let all = ["F", "F \\c", "F \\n", "F \\r 20", "f", "F \\h", "F \\* ROMAN", "G", "F mark"].map(|f| (f, false));
    assert_eq!(numbers(vec![para(None, &all)]), ["1", "1", "2", "20", "21", "", "XXIII", "1", "old"]);
    // Deleted ones don't count.
    assert_eq!(numbers(vec![para(None, &[("F", false), ("F", true)]), para(None, &[("F", false)])]).last().unwrap(), "2");
}

#[test]
fn numbers_start_anew_after_a_heading() {
    let fields = [("F \\s 1", false), ("F \\s 1", false)];
    let doc = vec![para(None, &fields), para(Some("Heading1"), &[]), para(None, &fields), para(Some("Heading2"), &[]), para(None, &fields)];
    assert_eq!(numbers(doc), ["1", "2", "1", "2", "3", "4"]);
}
