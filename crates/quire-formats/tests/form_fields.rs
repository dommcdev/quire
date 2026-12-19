//! Legacy form fields keep their `w:ffData` (checkbox, drop-down, and text input settings) through a
//! save, as Word reads them from there.

use std::io::{Read as _, Write as _};

use quire_model::{Block, FieldKind, Inline};

const ROOT_RELS: &str = r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#;

fn docx(body: &str) -> Vec<u8> {
    let ct = r#"<?xml version="1.0"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>"#;
    let doc = format!(r#"<?xml version="1.0" encoding="UTF-8"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>{body}<w:sectPr/></w:body></w:document>"#);
    let mut bytes = Vec::new();
    {
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(&mut bytes));
        let opts = zip::write::SimpleFileOptions::default();
        for (name, data) in [("[Content_Types].xml", ct), ("_rels/.rels", ROOT_RELS), ("word/document.xml", doc.as_str())] {
            z.start_file(name, opts).unwrap();
            z.write_all(data.as_bytes()).unwrap();
        }
        z.finish().unwrap();
    }
    bytes
}

/// A complex field whose `begin` character carries `ffdata`, with instruction `instr` and result `result`.
fn form(ffdata: &str, instr: &str, result: &str) -> String {
    let res = if result.is_empty() { String::new() } else { format!(r#"<w:r><w:t>{result}</w:t></w:r>"#) };
    format!(
        r#"<w:r><w:fldChar w:fldCharType="begin">{ffdata}</w:fldChar></w:r><w:r><w:instrText xml:space="preserve"> {instr} </w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r>{res}<w:r><w:fldChar w:fldCharType="end"/></w:r>"#
    )
}

const CHECK: &str = r#"<w:ffData><w:name w:val="C"/><w:enabled/><w:checkBox><w:sizeAuto/><w:default w:val="0"/></w:checkBox></w:ffData>"#;
const DROP: &str = r#"<w:ffData><w:name w:val="D"/><w:enabled/><w:ddList><w:result w:val="1"/><w:listEntry w:val="Alpha"/><w:listEntry w:val="Beta"/></w:ddList></w:ffData>"#;

#[test]
fn form_field_properties_survive_a_save() {
    let body = format!("<w:p>{}</w:p><w:p>{}</w:p>", form(CHECK, "FORMCHECKBOX", ""), form(DROP, "FORMDROPDOWN", ""));
    let doc = quire_formats::open(&docx(&body), "form.docx").unwrap();
    let fields: Vec<_> = doc
        .body
        .iter()
        .filter_map(|b| match b {
            Block::Para(p) => Some(p),
            _ => None,
        })
        .flat_map(|p| p.objects.iter())
        .filter_map(|o| match o {
            Inline::Field(f) => Some(f.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(fields.len(), 2);
    assert!(fields.iter().all(|f| f.kind == FieldKind::Other && f.form.is_some()));

    let saved = quire_formats::save(&doc, quire_formats::SaveFormat::Docx).unwrap();
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(&saved)).unwrap();
    let mut xml = String::new();
    z.by_name("word/document.xml").unwrap().read_to_string(&mut xml).unwrap();
    assert!(xml.contains("<w:checkBox><w:sizeAuto/>"), "checkbox settings lost: {xml}");
    assert!(xml.contains(r#"<w:listEntry w:val="Beta"/>"#), "drop-down entries lost");
    assert!(xml.contains("FORMDROPDOWN") && xml.contains("FORMCHECKBOX"));

    let again = quire_formats::open(&saved, "form-again.docx").unwrap();
    let kept = again.body.iter().filter_map(|b| match b { Block::Para(p) => Some(p), _ => None }).flat_map(|p| p.objects.iter()).filter(|o| matches!(o, Inline::Field(f) if f.form.is_some())).count();
    assert_eq!(kept, 2);
}
