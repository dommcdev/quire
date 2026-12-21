//! A paragraph mark inside a field's instruction is hidden with it: Word runs the paragraphs
//! together on one line, formatted as the first one.

use std::io::Write as _;

use quire_model::*;

/// Opens a package whose document body is `body`.
fn open(body: &str) -> Document {
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (name, xml) in [
        (
            "_rels/.rels",
            r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#.to_owned(),
        ),
        ("word/document.xml", format!(r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>{body}</w:body></w:document>"#)),
    ] {
        z.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(xml.as_bytes()).unwrap();
    }
    quire_formats::open(z.finish().unwrap().get_ref(), "f.docx").unwrap()
}

const BEGIN: &str = r#"<w:r><w:fldChar w:fldCharType="begin"/></w:r>"#;
const SEPARATE: &str = r#"<w:r><w:fldChar w:fldCharType="separate"/></w:r>"#;
const END: &str = r#"<w:r><w:fldChar w:fldCharType="end"/></w:r>"#;

#[test]
fn paragraph_marks_in_an_instruction_do_not_break_the_line() {
    // Word: "PreResTwo" on one right-aligned line, "Last" on the next.
    let doc = open(&format!(
        r#"<w:p><w:pPr><w:jc w:val="right"/></w:pPr><w:r><w:t>Pre</w:t></w:r>{BEGIN}<w:r><w:instrText> QUOTE </w:instrText></w:r></w:p>
        <w:p><w:r><w:instrText> "x" </w:instrText></w:r>{SEPARATE}<w:r><w:t>Res</w:t></w:r>{END}<w:r><w:t>Two</w:t></w:r></w:p>
        <w:p><w:r><w:t>Last</w:t></w:r></w:p>"#
    ));
    let paras: Vec<&Paragraph> = doc.body.iter().filter_map(|b| b.as_para()).collect();
    assert_eq!(paras.len(), 2);
    assert_eq!(paras[0].text, format!("Pre{OBJ}Two"));
    assert_eq!(paras[0].props.align, Some(Align::Right));
    assert!(matches!(&paras[0].objects[0], Inline::Field(f) if &*f.result == "Res"));
    assert_eq!(paras[1].text, "Last");
}

#[test]
fn paragraph_marks_in_a_result_still_break_the_line() {
    let doc = open(&format!(
        r#"<w:p>{BEGIN}<w:r><w:instrText> QUOTE "x" </w:instrText></w:r>{SEPARATE}<w:r><w:t>One</w:t></w:r></w:p><w:p>{END}<w:r><w:t>Two</w:t></w:r></w:p>"#
    ));
    let text: Vec<&str> = doc.body.iter().filter_map(|b| b.as_para().map(|p| p.text.as_str())).collect();
    assert_eq!(text, ["One", "Two"]);
}
