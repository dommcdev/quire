//! `w:dir` and `w:bdo` are read as the characters they stand for, which Word treats alike
//! (measured in Word).
use std::io::Write as _;

use quire_formats::{SaveFormat, open, save};

fn docx(body: &str) -> Vec<u8> {
    let ct = r#"<?xml version="1.0"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>"#;
    let rels = r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#;
    let doc = format!(r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>{body}<w:sectPr/></w:body></w:document>"#);
    let mut bytes = Vec::new();
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(&mut bytes));
    for (name, body) in [("[Content_Types].xml", ct), ("_rels/.rels", rels), ("word/document.xml", &doc)] {
        z.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(body.as_bytes()).unwrap();
    }
    z.finish().unwrap();
    bytes
}

#[test]
fn directions_are_kept_as_characters() {
    let run = |t: &str| format!(r#"<w:r><w:rPr><w:rtl/></w:rPr><w:t>{t}</w:t></w:r>"#);
    let body = format!(
        r#"<w:p><w:dir w:val="ltr">{}<w:bdo w:val="rtl">{}</w:bdo></w:dir><w:dir w:val="rtl">{}</w:dir><w:bdo w:val="ltr">{}</w:bdo></w:p>"#,
        run("a"), run("b"), run("c"), run("d")
    );
    let d = open(&docx(&body), "x.docx").unwrap();
    let text = "\u{202A}a\u{202E}b\u{202C}\u{202C}\u{202B}c\u{202C}\u{202D}d\u{202C}";
    let p = d.body[0].as_para().unwrap();
    assert_eq!(p.text, text);
    // (The characters aren't part of the runs.)
    assert_eq!((p.props_at(0).rtl, p.props_at(4).rtl), (None, Some(true)));
    let again = open(&save(&d, SaveFormat::Docx).unwrap(), "x.docx").unwrap();
    assert_eq!(again.body[0].as_para().unwrap().text, text);
}
