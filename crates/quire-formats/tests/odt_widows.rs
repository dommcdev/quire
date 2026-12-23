//! ODF text has no widow or orphan control unless `fo:widows` or `fo:orphans` asks for two lines or
//! more (measured in Word).

use std::io::{Cursor, Write};

fn widow_control(default: &str, own: &str) -> bool {
    let ns = r#"xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:style="urn:oasis:names:tc:opendocument:xmlns:style:1.0" xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0" xmlns:fo="urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0""#;
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let mut part = |name: &str, xml: String| {
        zip.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(xml.as_bytes()).unwrap();
    };
    part("mimetype", "application/vnd.oasis.opendocument.text".into());
    part("styles.xml", format!("<office:document-styles {ns}><office:styles>{default}</office:styles></office:document-styles>"));
    part("content.xml", format!(r#"<office:document-content {ns}><office:automatic-styles><style:style style:name="P1" style:family="paragraph"><style:paragraph-properties {own}/></style:style></office:automatic-styles><office:body><office:text><text:p text:style-name="P1">Text</text:p></office:text></office:body></office:document-content>"#));
    let check = |doc: &quire_model::Document| {
        let p = doc.body[0].as_para().unwrap();
        doc.styles.resolve_para(&p.props, &doc.numbering).widow_control.unwrap_or(true)
    };
    let doc = quire_formats::open(&zip.finish().unwrap().into_inner(), "a.odt").unwrap();
    // Saving keeps it.
    for (name, format) in [("b.odt", quire_formats::SaveFormat::Odt), ("b.docx", quire_formats::SaveFormat::Docx)] {
        let again = quire_formats::open(&quire_formats::save(&doc, format).unwrap(), name).unwrap();
        assert_eq!(check(&again), check(&doc), "{name}");
    }
    check(&doc)
}

#[test]
fn off_unless_two_lines_are_asked_for() {
    let default = |attrs: &str| format!(r#"<style:default-style style:family="paragraph"><style:paragraph-properties {attrs}/></style:default-style>"#);
    assert!(!widow_control("", ""));
    assert!(!widow_control(&default(""), ""));
    assert!(!widow_control("", r#"fo:widows="1" fo:orphans="1""#));
    assert!(widow_control("", r#"fo:widows="0" fo:orphans="2""#));
    assert!(widow_control("", r#"fo:orphans="2""#));
    assert!(widow_control(&default(r#"fo:widows="2" fo:orphans="2""#), ""));
    assert!(!widow_control(&default(r#"fo:widows="2" fo:orphans="2""#), r#"fo:widows="0" fo:orphans="0""#));
}
