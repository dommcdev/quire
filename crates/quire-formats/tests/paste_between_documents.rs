//! What pasting into another document brings along (as Word does).
use std::sync::Arc;

use quire_formats::docx;
use quire_model::*;

#[test]
fn styles_lists_notes_and_bookmarks_come_along() {
    let mut from = Document::default();
    let sheet = Arc::make_mut(&mut from.styles);
    sheet.default_chars.size = Some(30);
    let mut own = Style::para("Own", "Own Style");
    own.based_on = sheet.default_of(StyleKind::Paragraph).map(|s| s.id.clone());
    own.chars.bold = Some(true);
    sheet.upsert(own);
    let line = Some(Border::single(12, Rgb(0x123456)));
    let borders = Some(Borders { top: line, left: line, bottom: line, right: line, ..Default::default() });
    let mut grid = Style::para("Grid", "Own Grid");
    (grid.kind, grid.table) = (StyleKind::Table, Some(TableProps { borders, ..Default::default() }));
    sheet.upsert(grid);
    let list = Arc::make_mut(&mut from.numbering).add_list(ListKind::Numbered);
    from.footnotes = Arc::new(vec![Note { id: 1, blocks: vec![Block::para(Paragraph::new("new note", Arc::default()))], mark: None }]);
    let mut p = Paragraph::new("item", Arc::default());
    (p.props.style, p.props.numbering) = (Some("Own".into()), Some(Some(NumRef { num_id: list, level: 0 })));
    p.markers = vec![Marker { at: 0, kind: MarkerKind::BookmarkStart { id: 0, name: "here".into() } }, Marker { at: 4, kind: MarkerKind::BookmarkEnd { id: 0 } }];
    p.insert_object(4, Inline::FootnoteRef(1), &Arc::default());
    let mut t = Table::new(1, 1, 5000, Arc::default());
    t.props.style = Some("Grid".into());
    t.rows[0].cells[0].props.shading = Some(Some(Rgb(0xABCDEF)));
    let copied = docx::copy(&from, &[Block::para(p), Block::Table(Arc::new(t)), Block::para(Paragraph::default())]).unwrap();

    // There's a note, a list and another style of that id already.
    let mut to = Document::default();
    Arc::make_mut(&mut to.styles).upsert(Style::para("Own", "Something Else"));
    let there = Arc::make_mut(&mut to.numbering).add_list(ListKind::Bullet);
    to.footnotes = Arc::new(vec![Note { id: 1, blocks: vec![Block::para(Paragraph::new("old note", Arc::default()))], mark: None }]);
    let mut e = Editor::new(to);
    let before = e.doc.clone();
    e.paste_with(|doc| docx::paste(&copied, doc).unwrap());
    let d = docx::read(&docx::write(&e.doc).unwrap()).unwrap();

    let Block::Para(p) = &d.body[0] else { panic!() };
    let id = p.props.style.as_deref().unwrap();
    let style = d.styles.get(id).unwrap();
    assert_eq!((&*style.name, &*d.styles.get("Own").unwrap().name), ("Own Style", "Something Else"));
    let look = d.styles.resolve_char(Some(id), &CharProps::default());
    assert_eq!((look.bold, look.size), (Some(true), Some(30)));
    let num = p.props.numbering.flatten().unwrap().num_id;
    assert_eq!((d.numbering.kind_of(num), d.numbering.kind_of(there)), (Some(ListKind::Numbered), Some(ListKind::Bullet)));
    let Inline::FootnoteRef(note) = p.objects[0] else { panic!() };
    let text = |id| d.footnotes.iter().find(|n| n.id == id).unwrap().blocks[0].as_para().unwrap().plain_text();
    assert_eq!((text(note), text(1)), ("new note".into(), "old note".into()));
    assert_eq!(e.bookmarks().len(), 1);
    let Block::Table(t) = &d.body[1] else { panic!() };
    assert_eq!(d.styles.table_style(t.props.style.as_deref().unwrap()).1.unwrap().borders, borders);
    assert_eq!(t.rows[0].cells[0].props.shading, Some(Some(Rgb(0xABCDEF))));
    e.undo();
    assert!(e.doc.styles == before.styles && e.doc.numbering == before.numbering && e.doc.footnotes == before.footnotes);
}
