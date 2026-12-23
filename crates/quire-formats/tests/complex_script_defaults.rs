//! What text of a complex script is like where nothing says so: 12pt without defaults for runs in
//! the styles, else 10pt, whatever the size of other text (measured in Word). And its own
//! properties are kept.
use quire_formats::SaveFormat;
use quire_model::Block;
use std::io::{Cursor, Write};

fn open(styles: &str, rpr: &str) -> quire_model::Document {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let document = format!("<w:document><w:body><w:p><w:r><w:rPr>{rpr}</w:rPr><w:t>text</w:t></w:r></w:p></w:body></w:document>");
    for (name, xml) in [
        ("[Content_Types].xml", r#"<Types><Default Extension="xml" ContentType="application/xml"/></Types>"#),
        ("word/_rels/document.xml.rels", r#"<Relationships><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/></Relationships>"#),
        ("word/styles.xml", &format!("<w:styles>{styles}</w:styles>")),
        ("word/document.xml", &document),
    ] {
        zip.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(xml.as_bytes()).unwrap();
    }
    quire_formats::open(&zip.finish().unwrap().into_inner(), "a.docx").unwrap()
}

#[test]
fn the_size_without_one_is_words_own() {
    let size = |styles: &str| open(styles, "").styles.default_chars.cs_size;
    assert_eq!(size(""), Some(24));
    assert_eq!(size("<w:docDefaults/>"), Some(24));
    assert_eq!(size("<w:docDefaults><w:rPrDefault/></w:docDefaults>"), Some(20));
    assert_eq!(size(r#"<w:docDefaults><w:rPrDefault><w:rPr><w:sz w:val="36"/></w:rPr></w:rPrDefault></w:docDefaults>"#), Some(20));
}

#[test]
fn complex_script_properties_round_trip() {
    let d = open("", r#"<w:b/><w:bCs w:val="0"/><w:iCs/><w:sz w:val="60"/><w:rtl/><w:cs/><w:lang w:val="en-US" w:bidi="he-IL"/>"#);
    let run = |d: &quire_model::Document| {
        let Block::Para(p) = &d.body[0] else { panic!() };
        (*p.runs[0].props).clone()
    };
    let p = run(&d);
    assert_eq!((p.cs_bold, p.cs_italic, p.complex, p.cs_size), (Some(false), Some(true), Some(true), None));
    assert_eq!(p.cs_lang.as_deref(), Some("he-IL"));
    let back = quire_formats::open(&quire_formats::save(&d, SaveFormat::Docx).unwrap(), "b.docx").unwrap();
    assert_eq!(run(&back), p);
}
