//! `w:ruby`: the base and its reading are read, and written back as they were.

use std::io::{Cursor, Write};

use quire_model::*;

const RUBY: &str = r#"<w:ruby><w:rubyPr><w:rubyAlign w:val="distributeSpace"/><w:hps w:val="20"/><w:hpsRaise w:val="47"/><w:hpsBaseText w:val="48"/><w:lid w:val="ja-JP"/></w:rubyPr><w:rt><w:r><w:rPr><w:sz w:val="30"/></w:rPr><w:t>きもん</w:t></w:r></w:rt><w:rubyBase><w:r><w:rPr><w:b/><w:sz w:val="48"/></w:rPr><w:t>鬼門</w:t></w:r></w:rubyBase></w:ruby>"#;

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
fn ruby_is_read_and_kept() {
    let doc = quire_formats::docx::read(&docx(&format!("<w:p><w:r><w:t>a</w:t>{RUBY}<w:t>b</w:t></w:r></w:p>"))).unwrap();
    let saved = quire_formats::docx::write(&doc).unwrap();
    for doc in [&doc, &quire_formats::docx::read(&saved).unwrap()] {
        let p = doc.body[0].as_para().unwrap();
        assert_eq!(p.text, "a\u{FFFC}b");
        let Inline::Ruby(r) = &p.objects[0] else { panic!("no ruby") };
        assert_eq!((r.base.text.as_str(), r.text.text.as_str()), ("鬼門", "きもん"));
        assert_eq!((r.base.runs[0].props.bold, r.base.runs[0].props.size), (Some(true), Some(48)));
        // Word sets the reading in `w:hps`, whatever its runs say, raised by whole points.
        assert_eq!((r.text.runs[0].props.size, r.raise, r.align), (Some(20), 23.0, RubyAlign::DistributeSpace));
        assert_eq!(&*r.source_xml, RUBY);
    }
    assert!(quire_formats::html::write(&doc, &doc.body).contains("<ruby>鬼門<rt>きもん</rt></ruby>"));
}
