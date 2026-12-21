//! Strict documents write measures with a unit (`"72pt"`, `"2.54cm"`), which Word reads anywhere.

use quire_model::*;

fn docx_with_body(body: &str) -> Vec<u8> {
    let r = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    let w = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
    let doc_xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?><w:document xmlns:w="{w}"><w:body>{body}<w:sectPr/></w:body></w:document>"#
    );
    let files = [
        ("[Content_Types].xml", r#"<?xml version="1.0"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>"#.to_owned()),
        ("_rels/.rels", format!(r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="{r}/officeDocument" Target="word/document.xml"/></Relationships>"#)),
        ("word/document.xml", doc_xml),
    ];
    let mut bytes = Vec::new();
    {
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(&mut bytes));
        for (name, body) in &files {
            z.start_file(*name, zip::write::SimpleFileOptions::default())
                .unwrap();
            std::io::Write::write_all(&mut z, body.as_bytes()).unwrap();
        }
        z.finish().unwrap();
    }
    bytes
}

#[test]
fn measures_with_units_are_read() {
    let doc = quire_formats::docx::read(&docx_with_body(
        r#"<w:p><w:pPr><w:spacing w:before="30pt" w:line="24pt" w:lineRule="auto"/><w:ind w:start="2.54cm" w:hanging="18pt"/></w:pPr><w:r><w:rPr><w:spacing w:val="3pt"/><w:position w:val="10pt"/><w:sz w:val="1cm"/></w:rPr><w:t>x</w:t></w:r></w:p>"#,
    ))
    .unwrap();
    let p = doc.para(Story::Body, &doc.para_paths(Story::Body)[0]).unwrap();
    assert_eq!((p.props.indent_left, p.props.indent_first), (Some(1440), Some(-360)));
    assert_eq!((p.props.space_before, p.props.line), (Some(600), Some(LineSpacing::Multiple(2.0))));
    let c = &p.runs[0].props;
    // Font sizes count half-points, cut to whole ones: Word sets 1cm (28.35pt) at 28pt.
    assert_eq!((c.size, c.position, c.spacing), (Some(56), Some(20), Some(60)));
}
