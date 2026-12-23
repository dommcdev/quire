//! Text without `xml:space="preserve"` loses the white space at its ends, and its tabs are spaces;
//! run properties inside a style's paragraph properties are the style's (measured in Word).

use std::io::{Cursor, Write};

use quire_model::*;

fn open(parts: &[(&str, &str)]) -> Document {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, xml) in parts {
        zip.start_file(*name, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(
            xml.replacen(
                '>',
                r#" xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">"#,
                1,
            )
            .as_bytes(),
        )
        .unwrap();
    }
    quire_formats::open(&zip.finish().unwrap().into_inner(), "a.docx").unwrap()
}

#[test]
fn white_space_is_trimmed_unless_preserved() {
    let text = |t: &str| {
        let doc = open(&[("word/document.xml", &format!("<w:document><w:body><w:p><w:r><w:t>[</w:t>{t}<w:t>]</w:t></w:r></w:p></w:body></w:document>"))]);
        doc.para(Story::Body, &[0]).unwrap().text.to_string()
    };
    assert_eq!(text("<w:t>\n\t two\twords \n</w:t>"), "[two words]");
    assert_eq!(text("<w:t> </w:t>"), "[]");
    assert_eq!(text("<w:t>\u{a0}a\u{2002}</w:t>"), "[\u{a0}a\u{2002}]");
    assert_eq!(
        text("<w:t xml:space=\"preserve\">\ttwo\twords </w:t>"),
        "[\ttwo\twords ]"
    );
    // On the document it holds for all its text.
    let doc = open(&[(
        "word/document.xml",
        r#"<w:document xml:space="preserve"><w:body><w:p><w:r><w:t> a </w:t></w:r></w:p></w:body></w:document>"#,
    )]);
    assert_eq!(&*doc.para(Story::Body, &[0]).unwrap().text, " a ");
}

#[test]
fn inherited_spaces_survive_run_boundaries_and_respect_local_resets() {
    let doc = open(&[(
        "word/document.xml",
        r#"<w:document><w:body>
        <w:p xml:space='preserve'>
          <w:r><w:t>one </w:t></w:r>
          <w:r xml:space="default"><w:t> two </w:t></w:r>
          <w:r><w:t> three </w:t><w:t xml:space="default"> four </w:t></w:r>
        </w:p>
        <w:p><w:r><w:t> five </w:t></w:r><w:r xml:space="preserve"><w:t> six</w:t></w:r></w:p>
    </w:body></w:document>"#,
    )]);
    let bytes = quire_formats::save(&doc, quire_formats::SaveFormat::Docx).unwrap();
    for d in [&doc, &quire_formats::open(&bytes, "a.docx").unwrap()] {
        assert_eq!(
            d.para(Story::Body, &[0]).unwrap().text,
            "one two three four"
        );
        assert_eq!(d.para(Story::Body, &[1]).unwrap().text, "five six");
    }
}

#[test]
fn a_styles_paragraph_properties_can_hold_its_run_properties() {
    let doc = open(&[
        (
            "word/document.xml",
            "<w:document><w:body><w:p/></w:body></w:document>",
        ),
        (
            "word/_rels/document.xml.rels",
            r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="r1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/></Relationships>"#,
        ),
        (
            "word/styles.xml",
            r#"<w:styles><w:style w:type="paragraph" w:styleId="S"><w:name w:val="S"/><w:pPr><w:rPr><w:highlight w:val="green"/><w:sz w:val="40"/></w:rPr></w:pPr><w:rPr><w:sz w:val="30"/></w:rPr></w:style></w:styles>"#,
        ),
    ]);
    let c = doc.styles.resolve_char(Some("S"), &CharProps::default());
    assert!(matches!(c.highlight, Some(Highlight::Rgb(_))));
    assert_eq!(c.size, Some(30));
}
