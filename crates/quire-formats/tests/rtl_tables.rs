//! `w:bidiVisual` is read, and written back.
use std::io::{Cursor, Read, Write};

use quire_model::Block;

fn zip_of(tblpr: &str) -> Vec<u8> {
    let xml = format!(
        r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:tbl><w:tblPr>{tblpr}<w:tblW w:w="1000" w:type="dxa"/></w:tblPr><w:tblGrid><w:gridCol w:w="1000"/></w:tblGrid><w:tr><w:tc><w:p/></w:tc></w:tr></w:tbl><w:p/></w:body></w:document>"#
    );
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    zip.start_file("word/document.xml", zip::write::SimpleFileOptions::default()).unwrap();
    zip.write_all(xml.as_bytes()).unwrap();
    zip.finish().unwrap().into_inner()
}

#[test]
fn right_to_left_tables_round_trip() {
    for (xml, want) in [("<w:bidiVisual/>", Some(true)), ("<w:bidiVisual w:val=\"0\"/>", Some(false)), ("", None)] {
        let mut d = quire_formats::open(&zip_of(xml), "a.docx").unwrap();
        for _ in 0..2 {
            let Block::Table(t) = &d.body[0] else { panic!("a table") };
            assert_eq!(t.props.bidi, want);
            let saved = quire_formats::save(&d, quire_formats::SaveFormat::Docx).unwrap();
            let mut out = String::new();
            zip::ZipArchive::new(Cursor::new(&saved)).unwrap().by_name("word/document.xml").unwrap().read_to_string(&mut out).unwrap();
            assert_eq!(out.matches("w:bidiVisual").count(), usize::from(want.is_some()), "{out}");
            d = quire_formats::open(&saved, "a.docx").unwrap();
        }
    }
}
