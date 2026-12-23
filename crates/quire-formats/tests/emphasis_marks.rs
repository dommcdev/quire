//! Emphasis marks (`w:em`) are read and saved.
use std::io::{Cursor, Write};

use quire_model::{Emphasis, Story};

#[test]
fn emphasis_marks_survive_saving() {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    zip.start_file("word/document.xml", zip::write::SimpleFileOptions::default()).unwrap();
    let marks = ["none", "dot", "comma", "circle", "underDot"];
    let runs: String = marks.iter().map(|m| format!(r#"<w:r><w:rPr><w:em w:val="{m}"/></w:rPr><w:t>{m} </w:t></w:r>"#)).collect();
    write!(zip, r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p>{runs}</w:p></w:body></w:document>"#).unwrap();
    let doc = quire_formats::open(&zip.finish().unwrap().into_inner(), "a.docx").unwrap();
    let read: Vec<_> = doc.para(Story::Body, &[0]).unwrap().runs.iter().map(|r| r.props.emphasis).collect();
    assert_eq!(read, [Emphasis::None, Emphasis::Dot, Emphasis::Comma, Emphasis::Circle, Emphasis::UnderDot].map(Some));
    let saved = quire_formats::save(&doc, quire_formats::SaveFormat::Docx).unwrap();
    let xml = std::io::read_to_string(zip::ZipArchive::new(Cursor::new(saved)).unwrap().by_name("word/document.xml").unwrap()).unwrap();
    for m in marks {
        assert_eq!(xml.matches(&format!(r#"<w:em w:val="{m}"/>"#)).count(), 1, "{xml}");
    }
}
