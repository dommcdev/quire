//! A row's own borders (`w:tblPrEx/w:tblBorders`) are read and saved.
use std::io::{Cursor, Write};

use quire_model::{Block, BorderStyle};

#[test]
fn row_borders_survive_saving() {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    zip.start_file("word/document.xml", zip::write::SimpleFileOptions::default()).unwrap();
    write!(zip, r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:tbl><w:tblPr/><w:tblGrid><w:gridCol w:w="900"/></w:tblGrid><w:tr><w:tblPrEx><w:tblBorders><w:insideH w:val="single" w:sz="6" w:space="0" w:color="auto"/><w:insideV w:val="nil"/></w:tblBorders></w:tblPrEx><w:trPr><w:cantSplit/></w:trPr><w:tc><w:p/></w:tc></w:tr></w:tbl><w:p/></w:body></w:document>"#).unwrap();
    let mut bytes = zip.finish().unwrap().into_inner();
    for _ in 0..2 {
        let doc = quire_formats::open(&bytes, "a.docx").unwrap();
        let Block::Table(t) = &doc.body[0] else { panic!() };
        let b = t.rows[0].props.borders.unwrap();
        assert_eq!((b.between.unwrap().size, b.inside_v.unwrap().style, b.top), (6, BorderStyle::None, None));
        bytes = quire_formats::save(&doc, quire_formats::SaveFormat::Docx).unwrap();
    }
    let xml = std::io::read_to_string(zip::ZipArchive::new(Cursor::new(bytes)).unwrap().by_name("word/document.xml").unwrap()).unwrap();
    assert!(xml.find("<w:tblPrEx>").unwrap() < xml.find("<w:trPr>").unwrap() && xml.matches("<w:tblPrEx>").count() == 1);
}
