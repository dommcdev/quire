//! Styles without a `w:styleId`, as PHPWord writes them, are found by their exact name (measured in Word).

use std::io::{Cursor, Write};

const W: &str = r#"xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main""#;

#[test]
fn a_style_without_an_id_goes_by_its_name() {
    const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    let rels = |r: &str| format!(r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{r}</Relationships>"#);
    let style = |id: &str, name: &str| format!(r#"<w:style w:type="character"{id}><w:name w:val="{name}"/><w:rPr><w:sz w:val="40"/></w:rPr></w:style>"#);
    let styles = [style("", "my style"), style(r#" w:styleId="""#, "empty"), style("", "heading 1")].concat();
    let used = ["my style", "empty", "heading 1", "mystyle", "My Style"];
    let runs: String = used.iter().map(|s| format!(r#"<w:p><w:r><w:rPr><w:rStyle w:val="{s}"/></w:rPr><w:t>x</w:t></w:r></w:p>"#)).collect();
    let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, text) in [
        ("[Content_Types].xml", r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/></Types>"#.to_owned()),
        ("_rels/.rels", rels(&format!(r#"<Relationship Id="rId1" Type="{REL}/officeDocument" Target="word/document.xml"/>"#))),
        ("word/_rels/document.xml.rels", rels(&format!(r#"<Relationship Id="rId1" Type="{REL}/styles" Target="styles.xml"/>"#))),
        ("word/document.xml", format!("<w:document {W}><w:body>{runs}<w:sectPr/></w:body></w:document>")),
        ("word/styles.xml", format!("<w:styles {W}>{styles}</w:styles>")),
    ] {
        z.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(text.as_bytes()).unwrap();
    }
    let doc = quire_formats::open(&z.finish().unwrap().into_inner(), "a.docx").unwrap();
    let sizes: Vec<_> = doc.body.iter().filter_map(|b| b.as_para()).map(|p| doc.styles.resolve_char(None, &p.runs[0].props).size).collect();
    assert_eq!(sizes.iter().map(|s| *s == Some(40)).collect::<Vec<_>>(), [true, true, false, false, false]);
}
