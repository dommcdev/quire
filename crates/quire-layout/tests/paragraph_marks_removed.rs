//! Accepting a deleted paragraph mark leaves the joined text in the paragraph after it, and a
//! paragraph hidden down to its mark isn't there at all (all numbers measured in Word).
use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

fn doc(body: Vec<Block>) -> Document {
    let mut d = Document { body, ..Default::default() };
    let st = Arc::make_mut(&mut d.styles);
    st.default_chars.fonts = Fonts::all("Liberation Serif");
    st.default_chars.size = Some(22);
    st.default_para.space_after = Some(160);
    d.styles_changed();
    d
}

fn para(text: &str, props: ParaProps) -> Paragraph {
    let mut p = Paragraph::new(text, Arc::default());
    p.props = props;
    p
}

fn mark_deleted(mut p: Paragraph) -> Block {
    let rev = Revision { kind: RevKind::Delete, id: 1, author: "A".into(), date: None };
    Arc::make_mut(&mut p.mark).rev = Some(Arc::new(rev));
    Block::para(p)
}

fn hidden(props: ParaProps) -> Block {
    let chars = Arc::new(CharProps { hidden: Some(true), ..Default::default() });
    let mut p = Paragraph::new("secret", chars.clone());
    (p.props, p.mark) = (props, chars);
    Block::para(p)
}

/// The first line's top of the paragraph reading `text`.
fn top(l: &DocLayout, text: &str) -> f32 {
    l.pages[0]
        .items
        .iter()
        .find_map(|i| match i {
            Item::Para(p) if p.layout.shaped.text == text => Some(p.top()),
            _ => None,
        })
        .unwrap()
}

#[test]
fn surviving_mark_formats_joined_text() {
    let frame = ParaProps { extra: Some("<w:framePr w:w=\"3000\" w:wrap=\"around\" w:vAnchor=\"text\" w:hAnchor=\"margin\" w:xAlign=\"center\"/>".into()), indent_left: Some(1000), ..Default::default() };
    let right = ParaProps { align: Some(Align::Right), space_before: Some(200), ..Default::default() };
    // Even an empty paragraph's own formatting wins.
    for second in ["Bbb", ""] {
        let mut d = doc(vec![mark_deleted(para("Aaa ", frame.clone())), Block::para(para(second, right.clone()))]);
        d.resolve_changes(None, true);
        let Block::Para(p) = &d.body[0] else { panic!() };
        assert_eq!((d.body.len(), &*p.text, &p.props), (1, &*format!("Aaa {second}"), &right));
    }
    // Before a table, the defaults are left.
    let mut d = doc(vec![mark_deleted(para("Aaa", right)), Block::Table(Arc::new(Table::new(1, 1, 2000, Arc::default())))]);
    d.resolve_changes(None, true);
    let Block::Para(p) = &d.body[0] else { panic!() };
    assert_eq!(p.props, ParaProps { space_after: Some(0), ..Default::default() });
}

#[test]
fn hidden_paragraph_takes_no_room() {
    let plain = |s: &str| Block::para(para(s, ParaProps::default()));
    let spaced = || hidden(ParaProps { space_before: Some(600), space_after: Some(600), ..Default::default() });
    let gap = |body: Vec<Block>| {
        let l = Engine::new().layout(&doc(body));
        top(&l, "Mid") - top(&l, "Top")
    };
    let without = gap(vec![plain("Top"), plain("Mid")]);
    let with = gap(vec![plain("Top"), spaced(), spaced(), plain("Mid")]);
    assert!((with - without).abs() < 0.01, "{with} vs {without}");

    // In a cell too, but the cell's end always shows.
    let height = |blocks: Vec<Block>| {
        let mut t = Table::new(1, 1, 4000, Arc::default());
        t.rows[0].cells[0].blocks = blocks;
        let l = Engine::new().layout(&doc(vec![Block::Table(Arc::new(t)), plain("Low")]));
        top(&l, "Low")
    };
    let one = height(vec![plain("x")]);
    let two = height(vec![plain("x"), plain("y")]);
    assert!((height(vec![spaced(), plain("x")]) - one).abs() < 0.01);
    assert!((height(vec![plain("x"), hidden(ParaProps::default())]) - two).abs() < 0.01);
}
