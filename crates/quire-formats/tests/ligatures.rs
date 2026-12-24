//! `w14:ligatures` and whether a file's settings let fonts use them (measured in Word).
use quire_model::{Block, Story};
use std::io::{Cursor, Write};

/// What a run with `value` asks for, and whether the settings `compat` rule ligatures out.
fn read(value: &str, compat: &str) -> (Option<bool>, bool) {
    let ns = r#"xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml""#;
    let rel = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, xml) in [
        ("[Content_Types].xml", r#"<Types><Default Extension="xml" ContentType="application/xml"/></Types>"#.into()),
        ("_rels/.rels", format!(r#"<Relationships><Relationship Id="d" Type="{rel}/officeDocument" Target="word/document.xml"/></Relationships>"#)),
        ("word/_rels/document.xml.rels", format!(r#"<Relationships><Relationship Id="s" Type="{rel}/settings" Target="settings.xml"/></Relationships>"#)),
        ("word/settings.xml", format!("<w:settings {ns}><w:compat>{compat}</w:compat></w:settings>")),
        ("word/document.xml", format!(r#"<w:document {ns}><w:body><w:p><w:r><w:rPr><w14:ligatures w14:val="{value}"/></w:rPr><w:t>office</w:t></w:r></w:p></w:body></w:document>"#)),
    ] {
        zip.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(xml.as_bytes()).unwrap();
    }
    let doc = quire_formats::open(&zip.finish().unwrap().into_inner(), "ligatures.docx").unwrap();
    let Block::Para(_) = &doc.body[0] else { panic!("no paragraph") };
    (doc.para(Story::Body, &[0]).unwrap().runs[0].props.ligatures, doc.settings.no_ligatures)
}

fn set(name: &str, value: u8) -> String {
    format!(r#"<w:compatSetting w:name="{name}" w:uri="http://schemas.microsoft.com/office/word" w:val="{value}"/>"#)
}

#[test]
fn standard_ligatures_are_read() {
    for (value, used) in [("none", false), ("standard", true), ("standardContextual", true), ("contextual", false), ("historicalDiscretional", false), ("all", true)] {
        assert_eq!(read(value, "").0, Some(used), "{value}");
    }
}

#[test]
fn settings_can_rule_them_out() {
    let mode = |v| set("compatibilityMode", v);
    let features = |v| set("enableOpenTypeFeatures", v);
    assert!(!read("all", &mode(15)).1);
    assert!(read("all", &mode(14)).1);
    assert!(!read("all", &(mode(14) + &features(1))).1);
    assert!(read("all", &(mode(15) + &features(0))).1);
}
