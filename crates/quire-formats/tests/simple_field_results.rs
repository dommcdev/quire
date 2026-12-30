//! The result of a `w:fldSimple` is the runs in it, like any field's: not the white space the XML
//! is indented with (measured in Word), nor the instruction of a field in it.
use std::io::{Cursor, Write};

use quire_model::{Paragraph, Story};

fn paragraph(xml: &str) -> Paragraph {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    zip.start_file("word/document.xml", zip::write::SimpleFileOptions::default()).unwrap();
    write!(zip, r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p>{xml}</w:p></w:body></w:document>"#).unwrap();
    quire_formats::open(&zip.finish().unwrap().into_inner(), "a.docx").unwrap().para(Story::Body, &[0]).unwrap().clone()
}

/// The tag or runs that each starts with, and its result.
fn fields(p: &Paragraph) -> Vec<(&str, &str)> {
    p.fields().iter().map(|f| (&*p.markers[f.markers[0]].field_edge().unwrap().xml, &p.text[f.start..f.end])).collect()
}

#[test]
fn white_space_between_elements_is_not_text() {
    let p = paragraph("<w:fldSimple w:instr=\" DOCVARIABLE  a \">\n  <w:r>\n    <w:rPr><w:b/></w:rPr>\n    <w:t>JUNK </w:t>\n  </w:r>\n  <w:r>\n    <w:tab/>\n    <w:t>VALUE</w:t>\n  </w:r>\n</w:fldSimple>");
    assert_eq!(fields(&p), [(r#"<w:fldSimple w:instr=" DOCVARIABLE  a ">"#, "JUNK\tVALUE")]);
    assert_eq!(p.runs.iter().map(|r| r.props.bold).collect::<Vec<_>>(), [Some(true), None]);
}

#[test]
fn a_field_in_a_simple_field_is_part_of_its_result() {
    let inner = r#"<w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText>AUTHOR</w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r><w:r><w:t>me</w:t></w:r><w:r><w:fldChar w:fldCharType="end"/></w:r>"#;
    let p = paragraph(&format!(r#"<w:fldSimple w:instr="AUTOTEXT x"><w:r><w:t>by:</w:t></w:r>{inner}</w:fldSimple><w:r><w:t>after</w:t></w:r>"#));
    assert_eq!(fields(&p).iter().map(|f| f.1).collect::<Vec<_>>(), ["me", "by:me"]);
    assert_eq!(p.text, "by:meafter");
}
