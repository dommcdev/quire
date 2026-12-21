//! Word removes the moved source break in Final view (one fewer 22.5 pt paragraph).
use std::io::Write as _;
use quire_formats::{open, save, SaveFormat};

const ROOT_RELS: &str = r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#;

#[test]
fn moved_breaks_resolve_without_extra_suggestions() {
    let ct = r#"<?xml version="1.0"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>"#;
    let doc = r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>
        <w:p><w:pPr><w:rPr><w:moveFrom w:id="1" w:author="A"/></w:rPr></w:pPr></w:p>
        <w:p><w:pPr><w:rPr><w:moveTo w:id="2" w:author="A"/></w:rPr></w:pPr><w:r><w:t>A</w:t></w:r></w:p>
        <w:p><w:r><w:t>B</w:t></w:r></w:p><w:sectPr/></w:body></w:document>"#;
    let mut bytes = Vec::new();
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(&mut bytes));
    for (name, body) in [("[Content_Types].xml", ct), ("_rels/.rels", ROOT_RELS), ("word/document.xml", doc)] {
        z.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(body.as_bytes()).unwrap();
    }
    z.finish().unwrap();
    let mut accepted = open(&bytes, "x.docx").unwrap();
    assert_eq!(accepted.body.len(), 3);
    assert!(accepted.changes().is_empty());
    let mut rejected = open(&save(&accepted, SaveFormat::Docx).unwrap(), "x.docx").unwrap();
    accepted.resolve_changes(None, true);
    rejected.resolve_changes(None, false);
    assert_eq!(accepted.plain_text(), "A\nB\n");
    assert_eq!(rejected.plain_text(), "\nAB\n");
}
