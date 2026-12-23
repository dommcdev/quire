//! Paragraph and cell shading of `auto` takes away a style's shading, and is written back.

use std::io::{Cursor, Write};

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
fn auto_shading_overrides_a_styles() {
    let body = r#"<w:p><w:pPr><w:shd w:val="clear" w:color="auto" w:fill="auto"/></w:pPr></w:p><w:p/>"#;
    let doc = quire_formats::docx::read(&docx(body)).unwrap();
    let saved = quire_formats::docx::write(&doc).unwrap();
    for doc in [&doc, &quire_formats::docx::read(&saved).unwrap()] {
        let shading = |i: usize| doc.body[i].as_para().unwrap().props.shading;
        assert_eq!((shading(0), shading(1)), (Some(None), None));
    }
}

#[test]
fn a_cells_auto_shading_is_kept() {
    let cell = |shd: &str| format!("<w:tc><w:tcPr>{shd}</w:tcPr><w:p/></w:tc>");
    let shds = [r#"<w:shd w:val="clear" w:color="auto" w:fill="auto"/>"#, r#"<w:shd w:val="nil"/>"#, "", r#"<w:shd w:val="clear" w:fill="FF0000"/>"#];
    let body = format!("<w:tbl><w:tblPr/><w:tblGrid/><w:tr>{}</w:tr></w:tbl><w:p/>", shds.map(cell).concat());
    let doc = quire_formats::docx::read(&docx(&body)).unwrap();
    let saved = quire_formats::docx::write(&doc).unwrap();
    for doc in [&doc, &quire_formats::docx::read(&saved).unwrap()] {
        let quire_model::Block::Table(t) = &doc.body[0] else { panic!() };
        let got: Vec<_> = t.rows[0].cells.iter().map(|c| c.props.shading).collect();
        assert_eq!(got, [Some(None), None, None, Some(Some(quire_model::Rgb(0xFF0000)))]);
    }
}
