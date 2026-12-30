//! What stands in a field's result or between paragraphs, rows and cells has to outlast saving, though the
//! model has a field as one object.

use std::io::{Read, Write};
use std::sync::Arc;

use quire_formats::docx;
use quire_model::{Block, CharProps, Document, Inline};

fn read(body: &str) -> Document {
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let o = zip::write::SimpleFileOptions::default();
    let rel = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    let parts = [
        ("[Content_Types].xml", r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>"#.to_owned()),
        ("_rels/.rels", format!(r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="r1" Type="{rel}/officeDocument" Target="word/document.xml"/></Relationships>"#)),
        ("word/_rels/document.xml.rels", format!(r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="lnk" Type="{rel}/hyperlink" Target="http://a.test/" TargetMode="External"/></Relationships>"#)),
        ("word/document.xml", format!(r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:r="{rel}"><w:body>{body}</w:body></w:document>"#)),
    ];
    for (name, xml) in parts {
        z.start_file(name, o).unwrap();
        z.write_all(xml.as_bytes()).unwrap();
    }
    read_file(&z.finish().unwrap().into_inner())
}

fn read_file(file: &[u8]) -> Document {
    docx::read(file).unwrap()
}

/// The document part, saved.
fn saved(d: &Document) -> String {
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(docx::write(d).unwrap())).unwrap();
    let mut s = String::new();
    z.by_name("word/document.xml").unwrap().read_to_string(&mut s).unwrap();
    s.replace(r#"<w:t xml:space="preserve">"#, "<w:t>")
}

const BEGIN: &str = r#"<w:r><w:fldChar w:fldCharType="begin"/></w:r>"#;
const SEPARATE: &str = r#"<w:r><w:fldChar w:fldCharType="separate"/></w:r>"#;
const END: &str = r#"<w:r><w:fldChar w:fldCharType="end"/></w:r>"#;

fn field(instruction: &str, result: &str) -> String {
    format!(r#"{BEGIN}<w:r><w:instrText xml:space="preserve"> {instruction} </w:instrText></w:r>{SEPARATE}{result}{END}"#)
}

#[test]
fn a_result_is_saved_as_it_was() {
    let inner = r#"<w:bookmarkStart w:id="1" w:name="cite"/><w:r><w:t>(</w:t></w:r><w:hyperlink w:anchor="_ENREF_1" w:tooltip="Smith, 2001" w:history="1"><w:r w:rsidR="00AA0001"><w:rPr><w:i/></w:rPr><w:t>1</w:t></w:r></w:hyperlink><w:r><w:t>)</w:t></w:r><w:bookmarkEnd w:id="1"/>"#;
    for whole in [
        field("ADDIN EN.CITE", inner),
        field("REF there", inner),
        format!(r#"<w:fldSimple w:instr=" CITATION Smi01 ">{inner}</w:fldSimple>"#),
        // Fields in the instruction of one without a result, and one in a table of contents.
        format!("{BEGIN}<w:r><w:instrText>MACROBUTTON M </w:instrText></w:r>{}{END}", field("SEQ Eqn", "")),
        field("TOC", &format!("<w:r><w:t>One</w:t></w:r>{}<w:r><w:t>.</w:t></w:r>", field("SEQ chapter", "<w:r><w:t>1</w:t></w:r>"))),
    ] {
        let d = read(&format!("<w:p><w:r><w:t>a</w:t></w:r>{whole}<w:r><w:t>b</w:t></w:r></w:p>"));
        assert!(saved(&d).contains(&whole), "{whole}\n{}", saved(&d));
        assert_eq!(read_file(&docx::write(&d).unwrap()).body[0].as_para().unwrap().text, d.body[0].as_para().unwrap().text);
    }
}

#[test]
fn a_changed_result_is_saved_as_changed() {
    let inner = r#"<w:bookmarkStart w:id="1" w:name="cite"/><w:hyperlink w:anchor="x"><w:r><w:t>1</w:t></w:r></w:hyperlink><w:r><w:t>)</w:t></w:r><w:bookmarkEnd w:id="1"/>"#;
    let source = read(&format!("<w:p>{}</w:p>", field("ADDIN EN.CITE", inner)));
    let edit = |change: &dyn Fn(&mut quire_model::Paragraph)| {
        let mut d = source.clone();
        let Block::Para(p) = &mut d.body[0] else { panic!() };
        change(Arc::make_mut(p));
        saved(&d)
    };
    let result = edit(&|p| {
        let Inline::Field(f) = &mut p.objects[0] else { panic!() };
        f.result = "2)".into();
    });
    let bold = edit(&|p| p.runs[0].props = Arc::new(CharProps { bold: Some(true), ..Default::default() }));
    let unmarked = edit(&|p| p.markers.clear());
    assert!(result.contains(">2)<") && !result.contains(">1<"), "{result}");
    assert!(bold.contains("<w:b/>"), "{bold}");
    assert!(!unmarked.contains("cite"), "{unmarked}");
    for x in [result, bold] {
        assert_eq!(x.matches(r#"w:name="cite""#).count(), 1, "{x}");
    }
}

#[test]
fn a_result_over_paragraphs_keeps_its_first_one() {
    let first = r#"<w:r><w:t>Smith.</w:t></w:r><w:r><w:rPr><w:i/></w:rPr><w:t>Title</w:t></w:r><w:hyperlink r:id="lnk" w:history="1"><w:r><w:t>a.test</w:t></w:r></w:hyperlink>"#;
    let d = read(&format!(r#"<w:p>{BEGIN}<w:r><w:instrText> ADDIN EN.REFLIST </w:instrText></w:r>{SEPARATE}{first}</w:p><w:p><w:r><w:t>Next</w:t></w:r>{END}</w:p>"#));
    assert!(saved(&d).contains(first), "{}", saved(&d));
}

#[test]
fn markers_between_blocks_are_kept() {
    let mark = |id: u32| format!(r#"<w:bookmarkStart w:id="{id}" w:name="b{id}"/>"#);
    let end = |id: u32| format!(r#"<w:bookmarkEnd w:id="{id}"/>"#);
    let cell = "<w:tc><w:p><w:r><w:t>x</w:t></w:r></w:p></w:tc>";
    let text_box = r#"<w:p><w:r><w:pict><v:shape xmlns:v="urn:schemas-microsoft-com:vml" style="width:50pt;height:20pt"><v:textbox><w:txbxContent><w:p/></w:txbxContent></v:textbox></v:shape></w:pict></w:r></w:p>"#;
    let body = [
        mark(1), text_box.into(), end(1),
        "<w:tbl>".into(), mark(2), "<w:tr>".into(), cell.into(), mark(3), cell.into(), end(3), "</w:tr>".into(), end(2), mark(4), "<w:tr>".into(), cell.into(), "</w:tr>".into(), end(4), "</w:tbl>".into(),
        r#"<w:permStart w:id="9" w:edGrp="everyone"/><w:p/><w:permEnd w:id="9"/><w:sectPr/>"#.into(),
    ].concat();
    let x = saved(&read(&body));
    for id in 1..=4 {
        let (from, to) = (x.find(&format!(r#"w:name="b{id}""#)), x.find(&end(id)));
        assert!(from.is_some() && from < to, "{id}: {x}");
    }
    assert!(x.contains("<w:permStart") && x.contains("<w:permEnd"), "{x}");
}
