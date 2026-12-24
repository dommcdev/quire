//! Word gives a border without `w:sz` no room, and draws it as thin as `w:sz="0"` and `"1"`
//! (measured in Word).
use std::io::{Cursor, Write};

use quire_model::Block;

#[test]
fn a_border_without_a_size_is_the_thinnest() {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    zip.start_file("word/document.xml", zip::write::SimpleFileOptions::default()).unwrap();
    write!(zip, r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:tbl><w:tblPr><w:tblBorders><w:top w:val="single"/><w:bottom w:val="single" w:sz="1"/></w:tblBorders></w:tblPr><w:tblGrid><w:gridCol w:w="900"/></w:tblGrid><w:tr><w:tc><w:p/></w:tc></w:tr></w:tbl><w:p/></w:body></w:document>"#).unwrap();
    let doc = quire_formats::open(&zip.finish().unwrap().into_inner(), "a.docx").unwrap();
    let Block::Table(t) = &doc.body[0] else { panic!() };
    let b = t.props.borders.unwrap();
    let (top, bottom) = (b.top.unwrap(), b.bottom.unwrap());
    assert_eq!((top.size, top.width_pt(), bottom.size, bottom.width_pt()), (0, 0.125, 1, 0.125));
}
