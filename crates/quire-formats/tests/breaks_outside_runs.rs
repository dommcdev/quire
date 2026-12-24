//! Breaks and symbols right in a paragraph, not in a run (as PHPWord writes breaks). Measured in Word.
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
fn breaks_outside_a_run_break() {
    let text = |inner: &str| {
        let d = quire_formats::docx::read(&docx(&format!("<w:p><w:r><w:t>one</w:t></w:r>{inner}<w:r><w:t>two</w:t></w:r></w:p>"))).unwrap();
        d.body[0].as_para().unwrap().text.clone()
    };
    let in_run = |tag: &str| text(&format!("<w:r>{tag}</w:r>"));
    for tag in ["<w:br/>", "<w:br w:type=\"page\"/>", "<w:br w:type=\"column\"/>", "<w:sym w:font=\"Symbol\" w:char=\"F061\"/>"] {
        assert_eq!(text(tag), in_run(tag), "{tag}");
        assert_eq!(text(tag).chars().count(), 7, "{tag}");
    }
    assert_eq!(text("<w:hyperlink w:anchor=\"x\"><w:br/></w:hyperlink>"), in_run("<w:br/>"));
    // Not a tab.
    assert_eq!(text("<w:tab/>"), "onetwo");
}
