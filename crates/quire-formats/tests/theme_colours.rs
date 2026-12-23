//! Colours from the theme win over the ones written beside them (measured in Word).
use std::io::{Cursor, Write};

use quire_model::{Block, Color, Document, Rgb};

const W: &str = r#"xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main""#;
const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

fn docx(body: &str, theme: bool, settings: &str) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let mut add = |name: &str, xml: String| {
        zip.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(xml.as_bytes()).unwrap();
    };
    add("[Content_Types].xml", r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>"#.into());
    add("_rels/.rels", format!(r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="a" Type="{REL}/officeDocument" Target="word/document.xml"/></Relationships>"#));
    let part = if theme { format!(r#"<Relationship Id="t" Type="{REL}/theme" Target="theme/theme1.xml"/>"#) } else { String::new() };
    add("word/_rels/document.xml.rels", format!(r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{part}<Relationship Id="s" Type="{REL}/settings" Target="settings.xml"/></Relationships>"#));
    add("word/settings.xml", format!("<w:settings {W}>{settings}</w:settings>"));
    if theme {
        let color = |n: &str, c: &str| format!(r#"<a:{n}><a:srgbClr val="{c}"/></a:{n}>"#);
        let colors = [("dk1", "000000"), ("lt1", "FFFFFF"), ("dk2", "1F497D"), ("lt2", "EEECE1"), ("accent1", "4F81BD"), ("accent2", "C0504D")].map(|(n, c)| color(n, c)).concat();
        add("word/theme/theme1.xml", format!(r#"<a:theme xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:themeElements><a:clrScheme name="x">{colors}</a:clrScheme></a:themeElements></a:theme>"#));
    }
    add("word/document.xml", format!("<w:document {W}><w:body>{body}</w:body></w:document>"));
    zip.finish().unwrap().into_inner()
}

/// The colours of a document's text, `None` for automatic.
fn inks(doc: &Document) -> Vec<Option<u32>> {
    let of = |b: &Block| match b.as_para().unwrap().runs[0].props.color.unwrap() {
        Color::Rgb(c) => Some(c.0),
        Color::Auto => None,
    };
    doc.body.iter().map(of).collect()
}

fn runs(colors: &[&str]) -> String {
    colors.iter().map(|c| format!("<w:p><w:r><w:rPr><w:color {c}/></w:rPr><w:t>x</w:t></w:r></w:p>")).collect()
}

fn near(a: &[Option<u32>], b: &[Option<u32>]) {
    let part = |c: u32, k: u32| (c >> k & 0xFF) as i32;
    let same = |a: Option<u32>, b: Option<u32>| match (a, b) {
        (Some(a), Some(b)) => [16, 8, 0].iter().all(|k| (part(a, *k) - part(b, *k)).abs() <= 1),
        _ => a == b,
    };
    assert!(a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same(*a, *b)), "{a:06X?} instead of {b:06X?}");
}

#[test]
fn text() {
    let body = runs(&[
        r#"w:val="DD8047" w:themeColor="accent2""#,
        r#"w:val="auto" w:themeColor="accent2""#,
        r#"w:val="DD8047" w:themeColor="accent2" w:themeTint="66""#,
        r#"w:val="DD8047" w:themeColor="accent2" w:themeShade="80""#,
        r#"w:val="DD8047" w:themeColor="none""#,
        r#"w:val="DD8047" w:themeColor="bogus""#,
        r#"w:val="DD8047" w:themeColor="text1""#,
    ]);
    let want = [Some(0xC0504D), Some(0xC0504D), Some(0xE5B8B7), Some(0x632423), None, Some(0xDD8047), Some(0)];
    let doc = quire_formats::docx::read(&docx(&body, true, "")).unwrap();
    near(&inks(&doc), &want);
    near(&inks(&quire_formats::docx::read(&quire_formats::docx::write(&doc).unwrap()).unwrap()), &want);
}

#[test]
fn other_names_and_no_theme() {
    let body = runs(&[r#"w:val="DD8047" w:themeColor="text1""#, r#"w:val="DD8047" w:themeColor="dark1""#, r#"w:val="DD8047" w:themeColor="accent1""#]);
    let map = r#"<w:clrSchemeMapping w:bg1="dark1" w:t1="light1" w:bg2="dark2" w:t2="light2" w:accent1="accent2"/>"#;
    near(&inks(&quire_formats::docx::read(&docx(&body, true, map)).unwrap()), &[Some(0xFFFFFF), Some(0), Some(0xC0504D)]);
    // Without a theme part Word's own theme applies.
    let body = runs(&[r#"w:val="DD8047" w:themeColor="background2""#, r#"w:val="DD8047" w:themeColor="hyperlink" w:themeTint="80""#]);
    near(&inks(&quire_formats::docx::read(&docx(&body, false, "")).unwrap()), &[Some(0xE8E8E8), Some(0x9ABFCA)]);
}

#[test]
fn shading() {
    let shds = [
        r#"w:val="clear" w:color="auto" w:fill="DD8047" w:themeFill="accent2""#,
        r#"w:val="clear" w:color="auto" w:themeFill="accent2" w:themeFillTint="66""#,
        r#"w:val="solid" w:color="00FF00" w:themeColor="accent1" w:themeTint="66" w:fill="FFFFFF""#,
        r#"w:val="clear" w:color="auto" w:fill="DD8047" w:themeFill="none""#,
        r#"w:val="clear" w:color="auto" w:fill="DD8047" w:themeFill="bogus""#,
    ];
    let body: String = shds.iter().map(|s| format!("<w:p><w:pPr><w:shd {s}/></w:pPr></w:p>")).collect();
    let doc = quire_formats::docx::read(&docx(&body, true, "")).unwrap();
    let saved = quire_formats::docx::write(&doc).unwrap();
    for doc in [&doc, &quire_formats::docx::read(&saved).unwrap()] {
        let got: Vec<Option<u32>> = doc.body.iter().map(|b| b.as_para().unwrap().props.shading.flatten().map(|c: Rgb| c.0)).collect();
        near(&got, &[Some(0xC0504D), Some(0xE5B8B7), Some(0xB8CCE4), None, Some(0xDD8047)]);
    }
}
