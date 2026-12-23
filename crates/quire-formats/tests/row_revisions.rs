use std::io::{Cursor, Write};

use quire_formats::{open, save, SaveFormat};
use quire_model::{Editor, Pos, RevKind, Story};

#[test]
fn accepting_new_text_does_not_accept_a_row_deletion() {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    zip.start_file(
        "word/document.xml",
        zip::write::SimpleFileOptions::default(),
    )
    .unwrap();
    zip.write_all(br#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>
        <w:tbl><w:tblPr/><w:tblGrid><w:gridCol w:w="900"/></w:tblGrid>
        <w:tr><w:trPr><w:del w:id="1" w:author="A &amp; B"/></w:trPr>
        <w:tc><w:p><w:r><w:t>original</w:t></w:r></w:p></w:tc></w:tr>
        </w:tbl><w:p/></w:body></w:document>"#).unwrap();
    let doc = open(&zip.finish().unwrap().into_inner(), "a.docx").unwrap();
    let mut e = Editor::new(doc);
    e.suggesting = Some(("C".into(), "2026-01-01T00:00:00Z".into()));
    e.move_to(Pos::body(&[1], 0), false);
    e.type_text("new");
    let changes = e.doc.changes();
    assert_eq!(changes.len(), 2);
    assert_eq!(
        (changes[0].kind, changes[0].id, &*changes[0].author),
        (RevKind::Delete, 1, "A & B")
    );
    assert_eq!(e.doc.para_at(&changes[0].start).unwrap().text, "original");
    assert_ne!(changes[1].id, 1);
    e.resolve_changes(Some(changes[1].id), true);
    let mut d = open(&save(&e.doc, SaveFormat::Docx).unwrap(), "a.docx").unwrap();
    assert_eq!(d.changes(), changes[..1]);
    d.insert_row(Story::Body, &[0], 0, true);
    d.resolve_changes(Some(1), true);
    assert_eq!(d.table(Story::Body, &[0]).unwrap().rows.len(), 1);
    assert!(d.changes().is_empty());
}
