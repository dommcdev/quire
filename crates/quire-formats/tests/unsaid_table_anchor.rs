//! Where floating tables count from when they don't say (measured in Word).
use quire_model::{AnchorRel, Block};
use std::io::{Cursor, Write};

fn document(body: &str) -> quire_model::Document {
    let xml = format!(r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>{body}</w:body></w:document>"#);
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    zip.start_file("word/document.xml", zip::write::SimpleFileOptions::default()).unwrap();
    zip.write_all(xml.as_bytes()).unwrap();
    quire_formats::docx::read(&zip.finish().unwrap().into_inner()).unwrap()
}

#[test]
fn a_floating_table_is_placed_from_the_top_margin_unless_it_says() {
    let anchors = |at: &str| {
        let doc = document(&format!(r#"<w:tbl><w:tblPr><w:tblpPr {at} w:tblpX="196" w:tblpY="553"/></w:tblPr><w:tblGrid><w:gridCol w:w="2000"/></w:tblGrid><w:tr><w:tc><w:p/></w:tc></w:tr></w:tbl><w:p/>"#));
        let Block::Table(t) = &doc.body[0] else { panic!() };
        let f = t.props.float.as_ref().unwrap();
        (f.h_anchor, f.v_anchor)
    };
    assert_eq!(anchors(""), (AnchorRel::Column, AnchorRel::Margin));
    assert_eq!(anchors(r#"w:vertAnchor="text" w:horzAnchor="text""#), (AnchorRel::Column, AnchorRel::Paragraph));
    assert_eq!(anchors(r#"w:vertAnchor="page" w:horzAnchor="margin""#), (AnchorRel::Margin, AnchorRel::Page));
}
