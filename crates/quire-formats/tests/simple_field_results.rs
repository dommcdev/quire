//! The result of a `w:fldSimple` is the runs in it, like any field's: not the white space the XML
//! is indented with (measured in Word), nor the instruction of a field in it.
use std::io::{Cursor, Write};

use quire_model::{Field, Inline, Paragraph, Story};

fn paragraph(xml: &str) -> Paragraph {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    zip.start_file("word/document.xml", zip::write::SimpleFileOptions::default()).unwrap();
    write!(zip, r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p>{xml}</w:p></w:body></w:document>"#).unwrap();
    quire_formats::open(&zip.finish().unwrap().into_inner(), "a.docx").unwrap().para(Story::Body, &[0]).unwrap().clone()
}

fn fields(p: &Paragraph) -> Vec<(&str, &str)> {
    p.objects.iter().filter_map(|o| if let Inline::Field(Field { instr, result, .. }) = o { Some((&**instr, &**result)) } else { None }).collect()
}

#[test]
fn white_space_between_elements_is_not_text() {
    let p = paragraph("<w:fldSimple w:instr=\" DOCVARIABLE  a \">\n  <w:r>\n    <w:rPr><w:b/></w:rPr>\n    <w:t>JUNK </w:t>\n  </w:r>\n  <w:r>\n    <w:tab/>\n    <w:t>VALUE</w:t>\n  </w:r>\n</w:fldSimple>");
    assert_eq!(fields(&p), [("DOCVARIABLE  a", "JUNK\tVALUE")]);
    assert_eq!(p.runs.last().unwrap().props.bold, Some(true));
}

#[test]
fn a_field_in_a_simple_field_is_part_of_its_result() {
    let inner = r#"<w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText>AUTHOR</w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r><w:r><w:t>me</w:t></w:r><w:r><w:fldChar w:fldCharType="end"/></w:r>"#;
    let p = paragraph(&format!(r#"<w:fldSimple w:instr="AUTOTEXT x"><w:r><w:t>by:</w:t></w:r>{inner}</w:fldSimple><w:r><w:t>after</w:t></w:r>"#));
    assert_eq!(fields(&p), [("AUTOTEXT x", "by:me")]);
    assert!(p.text.ends_with("after"));
}
