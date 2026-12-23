//! Directions of vertical text that keep East Asian letters upright, and squeezed punctuation.

use std::io::{Cursor, Write};

use quire_model::*;

fn docx(body: &str) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, xml) in [
        ("[Content_Types].xml", r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>"#.to_owned()),
        ("_rels/.rels", r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#.to_owned()),
        ("word/document.xml", format!(r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>{body}</w:body></w:document>"#)),
    ] {
        zip.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(xml.as_bytes()).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

#[test]
fn cells_with_upright_letters_are_told_apart() {
    let cell = |d: &str| format!(r#"<w:tc><w:tcPr><w:tcW w:w="2000" w:type="dxa"/><w:textDirection w:val="{d}"/></w:tcPr><w:p/></w:tc>"#);
    let body = format!(r#"<w:tbl><w:tblPr/><w:tblGrid><w:gridCol w:w="2000"/><w:gridCol w:w="2000"/></w:tblGrid><w:tr>{}{}</w:tr></w:tbl><w:p/>"#, cell("tbRl"), cell("tbRlV"));
    let doc = quire_formats::docx::read(&docx(&body)).unwrap();
    let saved = quire_formats::docx::read(&quire_formats::docx::write(&doc).unwrap()).unwrap();
    for doc in [&doc, &saved] {
        let Block::Table(t) = &doc.body[0] else { panic!() };
        let dirs: Vec<_> = t.rows[0].cells.iter().map(|c| c.props.text_dir).collect();
        assert_eq!(dirs, [TextDirection::TbRl, TextDirection::TbRlV]);
    }
}

#[test]
fn squeezed_punctuation_is_saved() {
    let mut doc = Document::default();
    std::sync::Arc::make_mut(&mut doc.settings).compress_punctuation = true;
    let saved = quire_formats::docx::read(&quire_formats::docx::write(&doc).unwrap()).unwrap();
    assert!(saved.settings.compress_punctuation);
    assert!(!quire_formats::docx::read(&docx("<w:p/>")).unwrap().settings.compress_punctuation);
}
