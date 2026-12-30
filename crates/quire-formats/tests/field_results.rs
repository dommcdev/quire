//! What stands in a field's result or between paragraphs, rows and cells has to outlast saving and editing.

use std::io::{Read, Write};

use quire_formats::docx;
use quire_model::{Document, Editor, Path, Pos, Selection, Story};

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

/// A paragraph of "ab", an EndNote citation of `CITE`, and "gh".
fn cited() -> Editor {
    Editor::new(read(&format!("<w:p><w:r><w:t>ab</w:t></w:r>{}<w:r><w:t>gh</w:t></w:r></w:p>", field("ADDIN EN.CITE", CITE))))
}

const CITE: &str = r#"<w:bookmarkStart w:id="1" w:name="cite"/><w:r><w:t>(</w:t></w:r><w:hyperlink w:anchor="x" w:tooltip="Smith" w:history="1"><w:r><w:rPr><w:i/></w:rPr><w:t>1</w:t></w:r></w:hyperlink><w:r><w:t>)</w:t></w:r><w:bookmarkEnd w:id="1"/>"#;

fn select(e: &mut Editor, a: usize, b: usize) {
    e.sel = Selection { anchor: Pos::new(Story::Body, Path::from_slice(&[0]), a), focus: Pos::new(Story::Body, Path::from_slice(&[0]), b) };
}

fn text(e: &Editor) -> &str {
    &e.doc.body[0].as_para().unwrap().text
}

/// Counts what's left of the citation: its marks, link, tooltip and bookmark.
fn left(x: &str) -> [usize; 4] {
    ["w:fldChar ", "<w:hyperlink ", "w:tooltip=\"Smith\"", "w:name=\"cite\""].map(|s| x.matches(s).count())
}

#[test]
fn formatting_changes_only_formatting() {
    let mut e = cited();
    select(&mut e, 0, 7);
    e.set_font("Arial", (false, true));
    e.set_style("Heading1");
    e.toggle_bold();
    let x = saved(&e.doc);
    assert_eq!(left(&x), [3, 1, 1, 1], "{x}");
    let (link, end) = (x.find("<w:hyperlink").unwrap(), x.find("</w:hyperlink>").unwrap());
    assert!(x[link..end].contains("<w:t>1</w:t>") && !x[link..end].contains("("), "{x}");
    assert_eq!(x.matches("<w:b/>").count(), x.matches("<w:t>").count(), "{x}");
}

#[test]
fn typing_beside_a_field_is_outside_of_it() {
    let mut e = cited();
    for at in [5, 2] {
        select(&mut e, at, at);
        e.type_text("X");
    }
    assert_eq!(text(&e), "abX(1)Xgh");
    let f = e.doc.body[0].as_para().unwrap().fields()[0];
    assert_eq!((f.start, f.end), (3, 6));
    // In it, it's part of the result.
    select(&mut e, 4, 4);
    e.type_text("Y");
    let x = saved(&e.doc);
    let (from, to) = (x.find("\"separate\"").unwrap(), x.find("\"end\"").unwrap());
    assert!(x[from..to].contains("Y") && !x[from..to].contains("X"), "{x}");
}

#[test]
fn fields_are_copied_and_deleted_whole() {
    let mut e = cited();
    // From "b" into the citation.
    select(&mut e, 1, 3);
    let blocks = e.selected_blocks();
    assert_eq!(e.selected_text(), "b(1)");
    e.delete_forward(false);
    assert_eq!((text(&e), left(&saved(&e.doc))[0]), ("agh", 0));
    select(&mut e, 3, 3);
    e.paste_blocks(blocks);
    assert_eq!(text(&e), "aghb(1)");
    assert_eq!(left(&saved(&e.doc))[..3], [3, 1, 1]);
    // Backspace after a field selects it first.
    e.backspace(false);
    assert_eq!((text(&e), e.selected_text()), ("aghb(1)", "(1)".to_owned()));
    e.backspace(false);
    assert_eq!((text(&e), left(&saved(&e.doc))[0]), ("aghb", 0));
    e.undo();
    assert_eq!(left(&saved(&e.doc))[0], 3);
}

#[test]
fn a_replaced_result_stays_a_field() {
    let mut e = cited();
    select(&mut e, 2, 5);
    e.type_text("new");
    let x = saved(&e.doc);
    let (from, to) = (x.find("\"separate\"").unwrap(), x.find("\"end\"").unwrap());
    assert_eq!(text(&e), "abnewgh");
    assert!(x[from..to].contains("new") && !x[from..to].contains("gh"), "{x}");
}

#[test]
fn a_simple_field_split_over_paragraphs_is_written_as_runs() {
    let mut e = Editor::new(read(r#"<w:p><w:fldSimple w:instr=" TITLE "><w:r><w:t>onetwo</w:t></w:r></w:fldSimple></w:p>"#));
    select(&mut e, 3, 3);
    e.enter();
    let x = saved(&e.doc);
    assert!(!x.contains("fldSimple") && x.matches("w:fldChar ").count() == 3 && x.contains("> TITLE </w:instrText>"), "{x}");
}

#[test]
fn changes_in_and_around_fields_are_accepted_and_rejected() {
    let del = |id: u32, inner: &str| format!(r#"<w:del w:id="{id}" w:author="A">{inner}</w:del>"#);
    let part = field("ADDIN EN.CITE", &format!(r#"<w:r><w:t>one</w:t></w:r>{}"#, del(1, "<w:r><w:delText>two</w:delText></w:r>")));
    let all = del(2, &field("ADDIN EN.CITE", "<w:r><w:delText>three</w:delText></w:r>").replace("instrText", "delInstrText"));
    let d = read(&format!("<w:p>{part}{all}</w:p>"));
    let x = saved(&d);
    assert!(x.matches("<w:delInstrText").count() == 1 && x.matches("<w:instrText").count() == 1, "{x}");
    for (accept, result, marks) in [(true, "one", 3), (false, "onetwothree", 6)] {
        let mut d = d.clone();
        d.resolve_changes(None, accept);
        let x = saved(&d);
        assert_eq!((&*d.body[0].as_para().unwrap().text, x.matches("w:fldChar ").count()), (result, marks), "{x}");
        assert!(!x.contains("<w:del") && !x.contains("delInstrText"), "{x}");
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
