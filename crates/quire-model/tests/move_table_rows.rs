use quire_model::*;
use std::sync::Arc;

#[test]
fn nested_rows_move_only_in_their_own_table() {
    let mut outer = Table::new(2, 1, 3200, Arc::default());
    let inner = Table::new(2, 1, 2800, Arc::default());
    outer.rows[0].cells[0]
        .blocks
        .insert(0, Block::Table(Arc::new(inner)));
    let mut doc = Document::default();
    doc.body = vec![Block::Table(Arc::new(outer))];
    let mut ed = Editor::new(doc);
    ed.move_to(Pos::body(&[0, 0, 0, 0, 0, 0, 0], 0), false);
    ed.type_text("A");
    assert!(ed.move_table_rows(true));
    let moved = Pos::body(&[0, 0, 0, 0, 1, 0, 0], 1);
    assert_eq!(ed.sel.focus, moved);
    assert_eq!(
        ed.doc.para(Story::Body, &moved.path).unwrap().plain_text(),
        "A"
    );
    assert!(!ed.move_table_rows(true));
    ed.sel.anchor = Pos::body(&[0, 1, 0, 0], 0);
    assert!(!ed.move_table_rows(false));
    assert!(ed.undo());
    assert_eq!(ed.sel.focus, Pos::body(&[0, 0, 0, 0, 0, 0, 0], 1));
}
