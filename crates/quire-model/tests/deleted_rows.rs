//! Tables with their tracked changes accepted, as Word prints them (measured in Word).
use std::sync::Arc;

use quire_model::*;

fn revision(kind: RevKind) -> Option<Arc<Revision>> {
    Some(Arc::new(Revision { kind, id: 9, author: "A".into(), date: None }))
}

fn para(text: &str, align: Option<Align>, mark_deleted: bool) -> Block {
    let mut p = Paragraph::new(text, Arc::default());
    p.props.align = align;
    p.props.space_after = Some(400);
    if mark_deleted {
        Arc::make_mut(&mut p.mark).rev = revision(RevKind::Delete);
    }
    Block::para(p)
}

/// A table with a row for each change and the row's number in its cells.
fn table(marks: &[Option<&str>]) -> Block {
    let mut t = Table::new(marks.len(), 2, 4000, Arc::default());
    for (i, (row, mark)) in t.rows.iter_mut().zip(marks).enumerate() {
        row.props.extra = mark.map(|_| REST.into());
        if let Some(xml) = *mark && xml != REST {
            let (id, kind) = if xml == DEL { (3, RevKind::Delete) } else { (4, RevKind::Insert) };
            let rev = Revision { id, kind, author: "A".into(), date: None };
            row.props.revisions.push((Arc::new(rev), xml.into()));
        }
        for c in &mut row.cells {
            c.blocks = vec![para(&i.to_string(), None, false)];
        }
    }
    Block::Table(Arc::new(t))
}

fn resolved(blocks: Vec<Block>, id: Option<u32>, accept: bool) -> Document {
    let mut d = Document { body: blocks, ..Default::default() };
    d.resolve_changes(id, accept);
    d
}

fn rows(d: &Document) -> Vec<(String, Option<Arc<str>>)> {
    d.body.iter().flat_map(|b| if let Block::Table(t) = b { t.rows.clone() } else { vec![] }).map(|r| (r.cells[0].blocks[0].as_para().unwrap().text.to_string(), r.props.extra.clone())).collect()
}

const DEL: &str = r#"<w:del w:id="3" w:author="A"/>"#;
const INS: &str = r#"<w:ins w:id="4" w:author="A"></w:ins>"#;
const REST: &str = r#"<w:cnfStyle w:val="0"/>"#;

#[test]
fn deleted_rows_go_with_whatever_is_in_them() {
    let t = || vec![table(&[None, Some(DEL), Some(INS), Some(REST)]), para("", None, false)];
    let row = |i: &str, x: Option<&str>| (i.to_string(), x.map(Into::into));
    assert_eq!(rows(&resolved(t(), None, true)), [row("0", None), row("2", Some(REST)), row("3", Some(REST))]);
    assert_eq!(rows(&resolved(t(), None, false)), [row("0", None), row("1", Some(REST)), row("3", Some(REST))]);
    // Only the change asked for.
    let d = resolved(t(), Some(3), true);
    assert_eq!(rows(&d), [row("0", None), row("2", Some(REST)), row("3", Some(REST))]);
    assert_eq!(d.changes().iter().map(|c| c.id).collect::<Vec<_>>(), [4]);
}

#[test]
fn a_table_with_no_rows_left_goes() {
    let d = resolved(vec![table(&[Some(DEL), Some(DEL)]), para("after", None, false)], None, true);
    assert!(matches!(&d.body[..], [Block::Para(p)] if p.text == "after"));
}

/// A deleted cell end takes the properties of the next cell's first paragraph, and in the last cell
/// the document's defaults, over the table style's.
#[test]
fn a_deleted_cell_end_takes_the_next_cells_properties() {
    let mut t = Table::new(1, 3, 6000, Arc::default());
    for (c, (align, deleted)) in t.rows[0].cells.iter_mut().zip([(Align::Center, true), (Align::Right, false), (Align::Center, true)]) {
        c.blocks = vec![para("x", Some(align), deleted)];
    }
    let mut d = Document { body: vec![Block::Table(Arc::new(t)), para("", None, false)], ..Default::default() };
    Arc::make_mut(&mut d.styles).default_para.space_after = Some(160);
    d.resolve_changes(None, true);
    let Block::Table(t) = &d.body[0] else { panic!("expected a table") };
    let got: Vec<_> = t.rows[0].cells.iter().map(|c| c.blocks[0].as_para().unwrap()).map(|p| (p.props.align, p.props.space_after)).collect();
    assert_eq!(got, [(Some(Align::Right), Some(400)), (Some(Align::Right), Some(400)), (None, Some(160))]);
}

/// Copied or dragged with the text around it, a table stays one, and so do the empty paragraphs beside it.
#[test]
fn a_table_among_copied_text_stays_whole() {
    let mut table = Table::new(2, 2, 6000, Default::default());
    table.rows[1].cells[1].props.shading = Some(Some(Rgb(0x123456)));
    let table = Block::Table(Arc::new(table));
    let para = |t: &str| Block::para(Paragraph::new(t, Default::default()));
    let body = vec![para("a"), para(""), table, para(""), para("b"), para("end")];
    let shape = |d: &Document| d.body.iter().map(|b| b.as_para().map_or("table".to_owned(), |p| p.text.clone())).collect::<Vec<_>>();
    let mut e = Editor::new(Document { body, ..Default::default() });
    e.sel = Selection { anchor: Pos::body(&[0], 0), focus: Pos::body(&[4], 1) };
    let copied = e.selected_blocks();
    let original = e.doc.clone();
    e.sel = Selection::caret(Pos::body(&[5], 3));
    e.paste_blocks(copied);
    assert_eq!(shape(&e.doc), ["a", "", "table", "", "b", "enda", "", "table", "", "b"]);
    let Block::Table(t) = &e.doc.body[7] else { panic!() };
    assert_eq!(t.rows[1].cells[1].props.shading, Some(Some(Rgb(0x123456))));

    let mut e = Editor::new(original);
    e.sel = Selection { anchor: Pos::body(&[0], 0), focus: Pos::body(&[4], 1) };
    assert!(e.move_selection(Pos::body(&[5], 3)));
    assert_eq!(shape(&e.doc), ["", "enda", "", "table", "", "b"]);
}
