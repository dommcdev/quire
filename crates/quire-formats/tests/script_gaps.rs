//! `w:autoSpaceDE` and `w:autoSpaceDN` are read and saved once.
use std::io::{Cursor, Write};

use quire_model::Story;

#[test]
fn auto_space_survives_saving() {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    zip.start_file("word/document.xml", zip::write::SimpleFileOptions::default()).unwrap();
    write!(zip, r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p><w:pPr><w:autoSpaceDE w:val="0"/><w:autoSpaceDN/></w:pPr><w:r><w:t>x</w:t></w:r></w:p></w:body></w:document>"#).unwrap();
    let doc = quire_formats::open(&zip.finish().unwrap().into_inner(), "a.docx").unwrap();
    let p = &doc.para(Story::Body, &[0]).unwrap().props;
    assert_eq!((p.auto_space_de, p.auto_space_dn), (Some(false), Some(true)));
    let saved = quire_formats::save(&doc, quire_formats::SaveFormat::Docx).unwrap();
    let xml = std::io::read_to_string(zip::ZipArchive::new(Cursor::new(saved)).unwrap().by_name("word/document.xml").unwrap()).unwrap();
    assert_eq!((xml.matches("<w:autoSpaceDE").count(), xml.matches("<w:autoSpaceDN").count()), (1, 1), "{xml}");
}
