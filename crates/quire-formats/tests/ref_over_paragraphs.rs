//! Word refreshes a `REF` when it prints: a result saved over several paragraphs is one again
//! when its bookmark is within a paragraph (measured in Word).
use std::io::{Cursor, Write};

use quire_model::{Block, Document, Inline};

const REF: &str = r#"<w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText> REF bm </w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r>"#;
const END: &str = r#"<w:r><w:fldChar w:fldCharType="end"/></w:r>"#;

fn open(body: &str) -> Document {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    zip.start_file("word/document.xml", zip::write::SimpleFileOptions::default()).unwrap();
    let xml = format!(r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>{body}</w:body></w:document>"#);
    zip.write_all(xml.as_bytes()).unwrap();
    quire_formats::open(&zip.finish().unwrap().into_inner(), "a.docx").unwrap()
}

fn t(s: &str) -> String {
    format!("<w:r><w:t>{s}</w:t></w:r>")
}

fn texts(d: &Document) -> Vec<String> {
    d.body.iter().filter_map(Block::as_para).map(|p| p.text.to_string()).collect()
}

#[test]
fn a_reference_within_a_paragraph_joins_its_result() {
    let field = format!("<w:p>{}{REF}{}</w:p><w:p>{}</w:p><w:p>{END}{}</w:p>", t("pre"), t("one"), t("two"), t("tail"));
    let start = r#"<w:bookmarkStart w:id="1" w:name="BM"/>"#;
    let end = r#"<w:bookmarkEnd w:id="1"/>"#;
    // The last bookmark ends after the last paragraph.
    let d = open(&format!("{field}{start}<w:p>{}</w:p>{end}", t("marked")));
    assert_eq!(texts(&d), ["pre\u{fffc}tail", "marked"]);
    let p = d.body[0].as_para().unwrap();
    assert!(matches!(&p.objects[0], Inline::Field(f) if &*f.instr == "REF bm" && &*f.result == "one two"), "{:?}", p.objects);
    assert!(p.markers.is_empty());
    assert_eq!(d.body[1].as_para().unwrap().markers.len(), 2);
    // Without the bookmark the result is Word's error, in one paragraph as well.
    assert_eq!(texts(&open(&field)), ["pre\u{fffc}tail"]);
    // A bookmark over paragraphs keeps them.
    let d = open(&format!("{field}{start}<w:p>{}</w:p><w:p>{end}{}</w:p>", t("a"), t("b")));
    assert_eq!(texts(&d), ["preone", "two", "tail", "a", "b"]);
    assert!(d.body[0].as_para().unwrap().markers.is_empty());
}
