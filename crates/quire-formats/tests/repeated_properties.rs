//! A property written twice, as LibreOffice does with fonts: the second one only changes what it
//! names (measured in Word in modes 11, 14 and 15, in runs, styles and list levels).
use quire_model::{Block, CharProps, FontRef, ParaProps, ThemeFont};
use std::io::{Cursor, Write};

fn props(ppr: &str, rpr: &str) -> (ParaProps, CharProps) {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let document = format!("<w:document><w:body><w:p><w:pPr>{ppr}</w:pPr><w:r><w:rPr>{rpr}</w:rPr><w:t>Text</w:t></w:r></w:p></w:body></w:document>");
    let types = r#"<Types><Default Extension="xml" ContentType="application/xml"/></Types>"#;
    for (name, xml) in [("[Content_Types].xml", types), ("word/document.xml", &document)] {
        zip.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(xml.as_bytes()).unwrap();
    }
    let doc = quire_formats::open(&zip.finish().unwrap().into_inner(), "a.docx").unwrap();
    let Block::Para(p) = &doc.body[0] else { panic!() };
    (p.props.clone(), (*p.props_at(0)).clone())
}

#[test]
fn second_fonts_only_change_the_slots_they_name() {
    let name = |n: &str| Some(FontRef::Name(n.into()));
    let courier = r#"<w:rFonts w:ascii="Courier New" w:hAnsi="Courier New" w:hint="eastAsia"/>"#;
    for (second, ascii, h_ansi, cs) in [
        (r#"<w:rFonts w:cs="Arial"/>"#, name("Courier New"), name("Courier New"), name("Arial")),
        (r#"<w:b/><w:rFonts/>"#, name("Courier New"), name("Courier New"), None),
        (r#"<w:rFonts w:ascii="Georgia"/>"#, name("Georgia"), name("Courier New"), None),
        (r#"<w:rFonts w:hAnsi="Georgia"/>"#, name("Courier New"), name("Georgia"), None),
        (r#"<w:rFonts w:asciiTheme="minorHAnsi"/>"#, ThemeFont::parse("minorHAnsi").map(FontRef::Theme), name("Courier New"), None),
    ] {
        let c = props("", &format!("{courier}{second}")).1;
        assert_eq!((c.fonts.ascii, c.fonts.h_ansi, c.fonts.cs), (ascii, h_ansi, cs), "{second}");
        assert_eq!(c.font_hint, Some(quire_model::FontHint::EastAsia), "{second}");
    }
}

#[test]
fn second_indents_and_spacing_only_change_the_sides_they_name() {
    let p = props(r#"<w:spacing w:before="480"/><w:spacing w:after="240"/><w:ind w:left="1440"/><w:ind w:right="720"/>"#, "").0;
    assert_eq!((p.space_before, p.space_after), (Some(480), Some(240)));
    assert_eq!((p.indent_left, p.indent_right), (Some(1440), Some(720)));
    assert_eq!(props(r#"<w:ind w:left="1440"/><w:ind w:left="720"/>"#, "").0.indent_left, Some(720));
}
