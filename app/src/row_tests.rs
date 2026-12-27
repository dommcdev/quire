use super::*;

fn pos(row: u32) -> Pos {
    Pos::new(Story::Body, Path::from_slice(&[0, row, 0, 0]), 0)
}

#[test]
fn move_backward_selection_preserves_order_and_undo() {
    let mut s = app();
    s.ed.sel = Selection {
        anchor: pos(2),
        focus: pos(1),
    };
    move_rows(&mut s, false);
    assert_eq!(heights(&s.ed.doc), [1200, 1800, 600]);
    assert_eq!(s.ed.sel.anchor, pos(1));
    assert_eq!(s.ed.sel.focus, pos(0));
    move_rows(&mut s, false); // boundary: no extra undo step
    s.ed.undo();
    assert_eq!(heights(&s.ed.doc), [600, 1200, 1800]);
    assert_eq!(s.ed.sel.anchor, pos(2));
    s.ed.redo();
    move_rows(&mut s, true);
    assert_eq!(heights(&s.ed.doc), [600, 1200, 1800]);
}

#[test]
fn move_caret_row_keeps_content_and_height_on_save() {
    let mut s = app();
    s.ed.type_text("Moved");
    move_rows(&mut s, true);
    assert_eq!(s.ed.sel.focus.path, pos(2).path);
    assert_eq!(s.ed.sel.focus.offset, 5);
    let data = quire_formats::save(&s.ed.doc, quire_formats::SaveFormat::Docx).unwrap();
    let doc = quire_formats::open(&data, "rows.docx").unwrap();
    assert_eq!(heights(&doc), [600, 1800, 1200]);
    assert_eq!(
        doc.para(Story::Body, &pos(2).path).unwrap().plain_text(),
        "Moved"
    );
}

#[test]
fn cannot_cross_pinned_or_merged_rows() {
    let mut s = app();
    let rows = &mut s.ed.doc.table_mut(Story::Body, &[0]).unwrap().rows;
    rows[0].props.header = true;
    rows[2].cells[0].props.v_merge = VMerge::Restart;
    move_rows(&mut s, false);
    move_rows(&mut s, true);
    assert_eq!(heights(&s.ed.doc), [600, 1200, 1800]);
    assert_eq!(s.ed.sel.focus, pos(1));
}

fn app() -> App {
    let mut t = Table::new(3, 1, 3200, Arc::default());
    t.props.borders = None;
    for (row, height) in t.rows.iter_mut().zip([600, 1200, 1800]) {
        row.props.height = Some((height, HeightRule::AtLeast));
    }
    let mut doc = Document::default();
    doc.body = vec![Block::Table(Arc::new(t))];
    let mut s = App::with_document(doc, None);
    s.ed.sel = Selection::caret(pos(1));
    s
}

fn heights(doc: &Document) -> Vec<i32> {
    doc.table(Story::Body, &[0])
        .unwrap()
        .rows
        .iter()
        .map(|r| r.props.height.unwrap().0)
        .collect()
}

#[test]
fn caret_distributes_whole_table_and_roundtrips() {
    let mut s = app();
    distribute_rows(&mut s);
    assert_eq!(heights(&s.ed.doc), [1200; 3]);
    let data = quire_formats::save(&s.ed.doc, quire_formats::SaveFormat::Docx).unwrap();
    let reopened = quire_formats::open(&data, "rows.docx").unwrap();
    assert_eq!(heights(&reopened), [1200; 3]);
    s.relayout();
    distribute_rows(&mut s);
    s.ed.undo();
    assert_eq!(heights(&s.ed.doc), [600, 1200, 1800]);
}

#[test]
fn backward_selection_limits_row_changes() {
    let mut s = app();
    s.ed.sel = Selection {
        anchor: pos(2),
        focus: pos(1),
    };
    distribute_rows(&mut s);
    assert_eq!(heights(&s.ed.doc), [600, 1500, 1500]);
}

#[test]
fn tall_contents_and_unequal_margins_still_fit() {
    let mut s = app();
    let t = s.ed.doc.table_mut(Story::Body, &[0]).unwrap();
    t.rows[0].props.height = Some((300, HeightRule::Exact));
    let cell = &mut t.rows[0].cells[0];
    cell.props.margins.top = Some(200);
    cell.blocks = (0..10)
        .map(|_| Block::para(Paragraph::new("Tall", Arc::default())))
        .collect();
    s.relayout();
    distribute_rows(&mut s);
    s.relayout();
    let sizes = &s.layout.table_rows[&Path::from_slice(&[0])];
    assert!(sizes[0].height > 100.0);
    for size in sizes {
        assert!((size.height - sizes[0].height).abs() < 0.05);
        assert!(size.height >= size.natural);
    }
}
