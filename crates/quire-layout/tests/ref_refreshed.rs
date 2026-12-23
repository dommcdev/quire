//! `REF` shows its bookmark's text, not the result saved with it (measured in Word).
use quire_layout::fields::{FieldState, eval_field};
use quire_model::*;
use std::sync::Arc;

#[test]
fn a_reference_shows_the_marked_text() {
    let shown = |instr: &str| {
        let mut marked = Paragraph::new("a new one", Arc::default());
        marked.markers.push(Marker { at: 2, kind: MarkerKind::BookmarkStart { id: 1, name: "BM".into() } });
        marked.markers.push(Marker { at: 5, kind: MarkerKind::BookmarkEnd { id: 1 } });
        let field = Field { kind: FieldKind::Other, instr: instr.into(), result: "old".into(), form: None };
        let mut p = Paragraph::default();
        p.insert_object(0, Inline::Field(field.clone()), &Arc::default());
        let doc = Document { body: vec![Block::para(p), Block::para(marked)], ..Default::default() };
        let mut state = FieldState::default();
        state.prepare(&doc);
        eval_field(&field, 0, 0, &state, None, false).to_string()
    };
    assert_eq!(shown("REF bm \\h"), "new");
    // Its paragraph's number is another matter.
    assert_eq!(shown("REF bm \\r \\h"), "old");
}
