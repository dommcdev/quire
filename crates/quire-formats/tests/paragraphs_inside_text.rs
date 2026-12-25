//! Paragraphs, tables, runs and breaks inside a `w:t` or `w:r`, as filled templates write them. Measured in Word.
use quire_model::{Align, Block, Paragraph};
use std::io::{Cursor, Write};

fn read(body: &str) -> Vec<Block> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, xml) in [
        ("[Content_Types].xml", r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>"#.to_owned()),
        ("_rels/.rels", r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#.to_owned()),
        ("word/document.xml", format!(r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>{body}</w:body></w:document>"#)),
    ] {
        zip.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(xml.as_bytes()).unwrap();
    }
    quire_formats::docx::read(&zip.finish().unwrap().into_inner()).unwrap().body.iter().cloned().collect()
}

fn paras(blocks: &[Block]) -> Vec<&Paragraph> {
    blocks.iter().map(|b| b.as_para().unwrap()).collect()
}

const ONE: &str = "<w:p><w:r><w:t>one</w:t></w:r></w:p>";
const TWO: &str = "<w:p><w:r><w:t>two</w:t></w:r></w:p>";

#[test]
fn paragraphs_inside_text_stand_alone() {
    let texts = |body: &str| paras(&read(body)).iter().map(|p| p.text.to_string()).collect::<Vec<_>>();
    // The outer paragraph ends empty after them.
    assert_eq!(texts(&format!("<w:p><w:r><w:t>{ONE}{TWO}</w:t></w:r></w:p>")), ["one", "two", ""]);
    assert_eq!(texts(&format!("<w:p><w:r>{ONE}{TWO}</w:r></w:p>")), ["one", "two", ""]);
    assert_eq!(texts(&format!("<w:p><w:hyperlink w:anchor=\"x\"><w:r><w:t>{ONE}{TWO}</w:t></w:r></w:hyperlink></w:p>")), ["one", "two", ""]);
    assert_eq!(texts(&format!("<w:p><w:r><w:t>before</w:t></w:r><w:r><w:t>aaa{ONE}{TWO}</w:t></w:r></w:p>")), ["beforeaaaone", "two", ""]);
    assert_eq!(texts(&format!("<w:p><w:r><w:t><w:p><w:r><w:t>{ONE}{TWO}</w:t></w:r></w:p></w:t></w:r></w:p>")), ["one", "two", "", ""]);
}

#[test]
fn the_first_takes_the_outer_direct_formatting() {
    let blocks = read(&format!(
        "<w:p><w:pPr><w:pStyle w:val=\"Q\"/><w:spacing w:before=\"600\" w:after=\"600\"/><w:jc w:val=\"right\"/></w:pPr><w:r><w:t><w:p><w:pPr><w:spacing w:after=\"0\"/></w:pPr></w:p>{TWO}</w:t></w:r></w:p>"
    ));
    let p = paras(&blocks);
    let of = |p: &Paragraph| (p.props.align, p.props.space_before, p.props.space_after, p.props.style.is_some());
    assert_eq!(of(p[0]), (Some(Align::Right), Some(600), Some(0), false));
    assert_eq!(of(p[1]), (None, None, None, false));
    assert_eq!(of(p[2]), (Some(Align::Right), Some(600), Some(600), true));
}

#[test]
fn a_table_inside_text_takes_the_text_before_it() {
    let blocks = read(&format!("<w:p><w:r><w:t>before<w:tbl><w:tblGrid><w:gridCol w:w=\"5000\"/></w:tblGrid><w:tr><w:tc>{ONE}</w:tc></w:tr></w:tbl></w:t></w:r></w:p>"));
    let Block::Table(t) = &blocks[0] else { panic!("no table") };
    assert_eq!(t.rows[0].cells[0].blocks[0].as_para().unwrap().text.to_string(), "beforeone");
    assert_eq!(blocks[1].as_para().unwrap().text.to_string(), "");
}

#[test]
fn runs_and_breaks_inside_text() {
    let blocks = read("<w:p><w:r><w:rPr><w:b/></w:rPr><w:t> aa <w:br/> bb <w:tab/><w:r><w:t>one</w:t></w:r></w:t></w:r></w:p>");
    let p = paras(&blocks)[0];
    assert_eq!(p.text.to_string(), "aa\n bbone");
    assert_eq!(p.runs.iter().map(|r| r.props.bold).collect::<Vec<_>>(), [Some(true), None]);
}
