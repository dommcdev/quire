//! The theme's complex-script font when it names none: the one it has for the script of the
//! document's complex-script language (measured in Word). And the kashida justifications are kept.
use std::io::{Cursor, Write};

use quire_model::{Align, Story};

fn open(lang: &str, jc: &str) -> quire_model::Document {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let w = r#"xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main""#;
    let rel = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    let theme = r#"<a:theme xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:themeElements><a:fontScheme name="x"><a:majorFont><a:latin typeface="Cambria"/><a:ea typeface=""/><a:cs typeface=""/><a:font script="Arab" typeface="Tahoma"/></a:majorFont><a:minorFont><a:latin typeface="Calibri"/><a:ea typeface=""/><a:cs typeface=""/><a:font script="Arab" typeface="Arial"/><a:font script="Hebr" typeface="David"/></a:minorFont></a:fontScheme></a:themeElements></a:theme>"#;
    for (name, xml) in [
        ("word/document.xml", format!(r#"<w:document {w}><w:body><w:p><w:pPr><w:jc w:val="{jc}"/></w:pPr><w:r><w:t>x</w:t></w:r></w:p></w:body></w:document>"#)),
        ("word/settings.xml", format!(r#"<w:settings {w}><w:themeFontLang w:val="en-US"{lang}/></w:settings>"#)),
        ("word/theme/theme1.xml", theme.into()),
        ("word/_rels/document.xml.rels", format!(r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="{rel}/settings" Target="settings.xml"/><Relationship Id="rId2" Type="{rel}/theme" Target="theme/theme1.xml"/></Relationships>"#)),
    ] {
        zip.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(xml.as_bytes()).unwrap();
    }
    quire_formats::open(&zip.finish().unwrap().into_inner(), "a.docx").unwrap()
}

#[test]
fn the_language_picks_the_font() {
    for (lang, minor, major) in [
        ("", "Times New Roman", "Times New Roman"),
        (r#" w:bidi="ar-SA""#, "Arial", "Tahoma"),
        (r#" w:bidi="fa-IR""#, "Arial", "Tahoma"),
        (r#" w:bidi="he-IL""#, "David", "Times New Roman"),
        (r#" w:bidi="x-none""#, "Times New Roman", "Times New Roman"),
        (r#" w:bidi="""#, "Calibri", "Cambria"),
    ] {
        let t = open(lang, "left").theme;
        assert_eq!((&*t.minor_cs, &*t.major_cs), (minor, major), "{lang}");
    }
}

#[test]
fn kashida_justification_is_kept() {
    for (jc, align) in [("lowKashida", Align::LowKashida), ("mediumKashida", Align::MediumKashida), ("highKashida", Align::HighKashida)] {
        let p = open("", jc).para(Story::Body, &[0]).unwrap().props.align;
        assert_eq!((p, align.as_ooxml()), (Some(align), jc));
    }
}
