//! `w:u` with only a color, or nothing, draws no line itself: it leaves whether there's one to the
//! styles, and changes its color (measured in Word, modes 11, 14 and 15).
use std::io::{Cursor, Read, Write};

use quire_model::{Color, Rgb, Story, Underline};

const NS: &str = r#"xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main""#;

fn docx(rpr: &str) -> Vec<u8> {
    let styles = format!(
        r#"<w:styles {NS}><w:style w:type="character" w:styleId="Red"><w:name w:val="Red"/><w:rPr><w:u w:val="double" w:color="FF0000"/></w:rPr></w:style><w:style w:type="character" w:styleId="Blue"><w:name w:val="Blue"/><w:basedOn w:val="Red"/><w:rPr><w:u w:color="0000FF"/></w:rPr></w:style><w:style w:type="character" w:styleId="Color"><w:name w:val="Color"/><w:rPr><w:u w:color="FF0000"/></w:rPr></w:style></w:styles>"#
    );
    let body = format!(r#"<w:document {NS}><w:body><w:p><w:r><w:rPr>{rpr}</w:rPr><w:t>x</w:t></w:r></w:p></w:body></w:document>"#);
    let rels = r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/></Relationships>"#;
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, xml) in [("word/document.xml", body.as_str()), ("word/styles.xml", &styles), ("word/_rels/document.xml.rels", rels)] {
        zip.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(xml.as_bytes()).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

/// The line of the text, and its color.
fn line(rpr: &str) -> (Underline, Option<Color>) {
    let d = quire_formats::open(&docx(rpr), "a.docx").unwrap();
    let p = d.para(Story::Body, &[0]).unwrap();
    let c = d.styles.resolve_char(p.props.style.as_deref(), &p.runs[0].props);
    (c.underline.unwrap_or_default(), c.underline_color)
}

#[test]
fn only_the_color_changes() {
    let (red, blue) = (Some(Color::Rgb(Rgb(0xFF0000))), Some(Color::Rgb(Rgb(0x0000FF))));
    assert_eq!(line(r#"<w:u w:color="0000FF"/>"#).0, Underline::None);
    assert_eq!(line("<w:u/>").0, Underline::None);
    assert_eq!(line(r#"<w:rStyle w:val="Color"/>"#).0, Underline::None);
    assert_eq!(line(r#"<w:rStyle w:val="Color"/><w:u w:val="single"/>"#), (Underline::Single, red));
    assert_eq!(line(r#"<w:rStyle w:val="Red"/><w:u/>"#), (Underline::Double, red));
    assert_eq!(line(r#"<w:rStyle w:val="Red"/><w:u w:color="0000FF"/>"#), (Underline::Double, blue));
    assert_eq!(line(r#"<w:rStyle w:val="Blue"/>"#), (Underline::Double, blue));
}

#[test]
fn an_edited_run_keeps_it() {
    let mut d = quire_formats::open(&docx(r#"<w:u w:color="0000FF"/>"#), "a.docx").unwrap();
    d.para_mut(Story::Body, &[0]).unwrap().insert_str(0, "y", &Default::default());
    let saved = quire_formats::save(&d, quire_formats::SaveFormat::Docx).unwrap();
    let mut xml = String::new();
    zip::ZipArchive::new(Cursor::new(saved)).unwrap().by_name("word/document.xml").unwrap().read_to_string(&mut xml).unwrap();
    assert!(xml.contains(r#"<w:u w:color="0000FF"/>"#), "{xml}");
}
