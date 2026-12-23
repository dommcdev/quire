//! What Word makes of `w:line` at or below zero: an exact height is a least one, and any other
//! an exact one.
use quire_model::{LineSpacing, Story};
use std::io::{Cursor, Write};

fn line(spacing: &str) -> LineSpacing {
    let document = format!(
        r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p><w:pPr><w:spacing {spacing}/></w:pPr><w:r><w:t>x</w:t></w:r></w:p></w:body></w:document>"#
    );
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, xml) in [
        (
            "[Content_Types].xml",
            r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>"#,
        ),
        (
            "_rels/.rels",
            r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#,
        ),
        ("word/document.xml", &document),
    ] {
        zip.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(xml.as_bytes()).unwrap();
    }
    let doc = quire_formats::open(&zip.finish().unwrap().into_inner(), "line.docx").unwrap();
    doc.para(Story::Body, &[0]).unwrap().props.line.unwrap()
}

#[test]
fn line_spacing_below_zero_swaps_exact_and_least() {
    assert_eq!(line(r#"w:line="-260" w:lineRule="auto""#), LineSpacing::Exact(260));
    assert_eq!(line(r#"w:line="-260""#), LineSpacing::Exact(260));
    assert_eq!(line(r#"w:line="-260" w:lineRule="atLeast""#), LineSpacing::Exact(260));
    assert_eq!(line(r#"w:line="-260" w:lineRule="exact""#), LineSpacing::AtLeast(260));
    assert_eq!(line(r#"w:line="0" w:lineRule="exact""#), LineSpacing::AtLeast(0));
    assert_eq!(line(r#"w:line="260" w:lineRule="exact""#), LineSpacing::Exact(260));
    assert_eq!(line(r#"w:line="0" w:lineRule="atLeast""#), LineSpacing::AtLeast(0));
    assert_eq!(line(r#"w:line="360""#), LineSpacing::Multiple(1.5));
}
