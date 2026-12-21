//! A table or cell width with no `w:type` is in twips, or a percentage when it ends in `%`
//! (measured in Word: cells of 1000, 1000 and 2500 are 50, 50 and 125pt wide).

use std::io::Write as _;

use quire_model::{Block, TblWidth, WidthType};

const ROOT_RELS: &str = r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#;

/// The width of the table and of its cells, read from these `w:tblW` and `w:tcW` attributes.
fn widths(tbl: &str, cells: &[&str]) -> (TblWidth, Vec<TblWidth>) {
    let ct = r#"<?xml version="1.0"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>"#;
    let tcs: String = cells.iter().map(|c| format!("<w:tc><w:tcPr><w:tcW {c}/></w:tcPr><w:p/></w:tc>")).collect();
    let doc = format!(r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:tbl><w:tblPr><w:tblW {tbl}/></w:tblPr><w:tr>{tcs}</w:tr></w:tbl><w:p/><w:sectPr/></w:body></w:document>"#);
    let mut bytes = Vec::new();
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(&mut bytes));
    for (name, body) in [("[Content_Types].xml", ct), ("_rels/.rels", ROOT_RELS), ("word/document.xml", &doc)] {
        z.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(body.as_bytes()).unwrap();
    }
    z.finish().unwrap();
    let d = quire_formats::open(&bytes, "x.docx").unwrap();
    let Some(Block::Table(t)) = d.body.iter().find(|b| matches!(b, Block::Table(_))) else { panic!("no table") };
    (t.props.width, t.rows[0].cells.iter().map(|c| c.props.width).collect())
}

#[test]
fn width_without_type_is_in_twips_or_percent() {
    let (t, c) = widths(r#"w:w="6000""#, &[r#"w:w="1000""#, r#"w:w="20%""#, r#"w:w="1000" w:type="auto""#]);
    assert_eq!((t.kind, t.w), (WidthType::Dxa, 6000));
    assert_eq!((c[0].kind, c[0].w), (WidthType::Dxa, 1000));
    assert_eq!((c[1].kind, c[1].w), (WidthType::Pct, 1000));
    assert_eq!(c[2].kind, WidthType::Auto);
}
