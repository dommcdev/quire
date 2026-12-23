//! A line break that clears floating objects (`w:br w:clear`) is read and written back.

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
fn clearing_breaks_are_kept() {
    let br = |clear: &str| format!(r#"<w:r><w:t>a</w:t><w:br w:type="textWrapping" w:clear="{clear}"/><w:t>b</w:t></w:r>"#);
    let body = format!("<w:p>{}{}{}<w:r><w:br/><w:t>c</w:t></w:r></w:p>", br("all"), br("left"), br("right"));
    let doc = quire_formats::docx::read(&docx(&body)).unwrap();
    let saved = quire_formats::docx::write(&doc).unwrap();
    for doc in [&doc, &quire_formats::docx::read(&saved).unwrap()] {
        let p = doc.body[0].as_para().unwrap();
        assert_eq!(p.text, "a\nba\nba\nb\nc");
        let clear: Vec<_> = p.runs.iter().filter_map(|r| r.props.clear).collect();
        assert_eq!(clear, [[true, true], [true, false], [false, true]]);
    }
}
