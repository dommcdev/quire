//! Word refreshes a `PAGEREF` when it prints: the paragraphs its saved result runs over are one,
//! with the formatting of the last (measured in Word, in modes 11, 14 and 15).
use std::io::{Cursor, Write};

use quire_model::{Block, Document, Inline};

const END: &str = r#"<w:r><w:fldChar w:fldCharType="end"/></w:r>"#;

fn open(body: &str) -> Document {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    zip.start_file("word/document.xml", zip::write::SimpleFileOptions::default()).unwrap();
    let xml = format!(r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>{body}</w:body></w:document>"#);
    zip.write_all(xml.as_bytes()).unwrap();
    quire_formats::open(&zip.finish().unwrap().into_inner(), "a.docx").unwrap()
}

fn t(s: &str) -> String {
    format!("<w:r><w:rPr><w:b/></w:rPr><w:t>{s}</w:t></w:r>")
}

fn p(indent: u32, xml: &str) -> String {
    format!(r#"<w:p><w:pPr><w:ind w:left="{indent}"/></w:pPr>{xml}</w:p>"#)
}

fn field(code: &str, lock: &str) -> String {
    format!(r#"<w:r><w:fldChar w:fldCharType="begin"{lock}/></w:r><w:r><w:instrText>{code}</w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r>"#)
}

fn paras(d: &Document) -> Vec<(String, i32)> {
    d.body.iter().filter_map(Block::as_para).map(|p| (p.text.to_string(), p.props.indent_left.unwrap_or(0) as i32)).collect()
}

#[test]
fn a_page_reference_joins_the_paragraphs_of_its_result() {
    let split = |lock: &str| p(720, &format!("{}{}{}", t("A"), field("PAGEREF bm", lock), t("one"))) + &p(1440, &format!("{}{END}{}", t("two"), t("tail")));
    let toc = |s: &str| format!(r#"<w:sdt><w:sdtPr><w:id w:val="5"/></w:sdtPr><w:sdtContent>{}{s}{}</w:sdtContent></w:sdt>"#, p(0, &(field("TOC", "") + &t("head"))), p(0, &(END.to_string() + &t("done"))));
    let want = |v: &[(&str, i32)]| v.iter().map(|(s, i)| (s.to_string(), *i)).collect::<Vec<_>>();

    assert_eq!(paras(&open(&split(""))), want(&[("A\u{fffc}tail", 1440)]));
    let d = open(&toc(&split("")));
    assert_eq!(paras(&d), want(&[("head", 0), ("A\u{fffc}tail", 1440), ("done", 0)]));
    let joined = d.body[1].as_para().unwrap();
    assert!(matches!(&joined.objects[0], Inline::Field(f) if &*f.instr == "PAGEREF bm" && &*f.result == "one two"), "{:?}", joined.objects);
    // The number is set like the instruction, not like the saved result.
    assert_eq!((joined.props_at(1).bold, joined.props_at(2).bold), (Some(true), None));
    // A locked one keeps its result, where it was.
    assert_eq!(paras(&open(&toc(&split(r#" w:fldLock="1""#)))), want(&[("head", 0), ("Aone", 720), ("twotail", 1440), ("done", 0)]));

    // Each entry's reference may end in the next entry, as Google Docs writes contents lists. The
    // first entry opens the content control.
    let next = |s: &str| format!("{END}{}{}{}", t(s), field("PAGEREF bm", ""), t("x"));
    let chain = format!("{}{}{}", p(0, &(field("TOC", "") + &t("1") + &field("PAGEREF bm", "") + &t("x"))), p(720, &next("2")), p(1440, &format!("{END}{}{END}", t("3"))));
    let d = open(&format!("<w:sdt><w:sdtPr/><w:sdtContent>{chain}</w:sdtContent></w:sdt>"));
    assert_eq!(paras(&d), want(&[("1\u{fffc}2\u{fffc}3", 1440)]));
    let sdt = d.body[0].as_para().unwrap().sdt.clone().unwrap();
    assert_eq!((sdt.open.len(), sdt.close), (1, 1));
    // The contents list's own begin and end stay.
    assert_eq!(d.body[0].as_para().unwrap().markers.len(), 2);
}
