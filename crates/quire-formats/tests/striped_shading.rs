//! Striped shading (`w:shd`) is read with its pattern and written back.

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
fn stripes_are_kept() {
    use quire_model::{Block, Rgb};
    let shd = |val: &str| format!(r#"<w:shd w:val="{val}" w:color="FF0000" w:fill="FFFF00"/>"#);
    let body = format!(
        "<w:p><w:pPr>{}</w:pPr><w:r><w:rPr>{}</w:rPr><w:t>a</w:t></w:r></w:p><w:tbl><w:tblGrid><w:gridCol w:w=\"900\"/></w:tblGrid><w:tr><w:tc><w:tcPr>{}</w:tcPr><w:p/></w:tc></w:tr></w:tbl><w:p><w:pPr>{}</w:pPr></w:p>",
        shd("thinHorzStripe"), shd("vertStripe"), shd("diagStripe"), shd("pct25")
    );
    let doc = quire_formats::docx::read(&docx(&body)).unwrap();
    let saved = quire_formats::docx::write(&doc).unwrap();
    for doc in [&doc, &quire_formats::docx::read(&saved).unwrap()] {
        let p = doc.body[0].as_para().unwrap();
        let of_para = p.props.shade_pattern.unwrap();
        assert_eq!((of_para.dots, of_para.fore, of_para.back), (0xFFFF_0000_0000_0000, Rgb(0xFF0000), Rgb(0xFFFF00)));
        assert_eq!(p.props.shading, Some(Some(of_para.mean)));
        assert_eq!(p.runs[0].props.shade_pattern.unwrap().dots, 0xF0F0_F0F0_F0F0_F0F0);
        let Block::Table(t) = &doc.body[1] else { panic!() };
        assert_eq!(t.rows[0].cells[0].props.shade_pattern.unwrap().dots, 0x0F1E_3C78_F0E1_C387);
        assert_eq!(doc.body[2].as_para().unwrap().props.shade_pattern, None);
    }
}
