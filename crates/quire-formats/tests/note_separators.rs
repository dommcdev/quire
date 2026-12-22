//! Footnote separators read from another format (`.doc`) survive saving as DOCX.
use std::sync::Arc;

use quire_formats::docx;
use quire_model::*;

#[test]
fn separators_without_a_source_part_keep_their_formatting() {
    let mut p = Paragraph::new("Body", Arc::default());
    p.insert_object(4, Inline::FootnoteRef(1), &Arc::default());
    let note = Note { id: 1, mark: None, blocks: vec![Block::para(Paragraph::new("Note", Arc::default()))] };
    let mut d = Document { body: vec![Block::para(p)], footnotes: Arc::new(vec![note]), ..Default::default() };
    let Block::Para(sep) = &mut Arc::make_mut(&mut d.footnote_separators)[0][0] else { unreachable!() };
    Arc::make_mut(sep).props.space_after = Some(200);
    let back = docx::read(&docx::write(&d).unwrap()).unwrap();
    let after = |i: usize| match &back.footnote_separators[i][0] {
        Block::Para(p) => (p.props.space_after, p.objects.len()),
        _ => panic!(),
    };
    assert_eq!((after(0), after(1)), ((Some(200), 1), (Some(0), 1)));
}
