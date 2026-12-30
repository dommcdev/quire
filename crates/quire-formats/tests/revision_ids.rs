//! Word joins neighbouring runs of the same formatting only if their revision IDs agree (measured in
//! Word: the lab's `seams5.py`), so the reader keeps them apart, and saving keeps the IDs.

use std::io::{Read, Write};

use quire_formats::docx;
use quire_model::{Block, Document, Paragraph};

pub fn read(body: &str) -> Document {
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
    docx::read(&z.finish().unwrap().into_inner()).unwrap()
}

/// The document part, saved.
fn saved(d: &Document) -> String {
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(docx::write(d).unwrap())).unwrap();
    let mut s = String::new();
    z.by_name("word/document.xml").unwrap().read_to_string(&mut s).unwrap();
    s
}

fn para(d: &Document, i: usize) -> &Paragraph {
    let Block::Para(p) = &d.body[i] else { panic!() };
    p
}

fn ends(p: &Paragraph) -> Vec<u32> {
    p.runs.iter().map(|r| r.end).collect()
}

fn run(attributes: &str) -> String {
    format!("<w:r {attributes}><w:t>x</w:t></w:r>")
}

#[test]
fn runs_with_other_ids_stay_apart() {
    for (a, b, joined) in [
        ("", "", true),
        (r#"w:rsidR="00AA0001""#, r#"w:rsidR="00AA0001""#, true),
        (r#"w:rsidR="00AA0001""#, r#"w:rsidR="00AA0002""#, false),
        (r#"w:rsidRPr="00AA0001""#, "", false),
        (r#"w:rsidDel="00AA0001""#, "", false),
        // None, zero and a malformed one stand for the paragraph's default.
        (r#"w:rsidR="00DEF000""#, "", true),
        (r#"w:rsidR="00000000""#, r#"w:rsidR="00DEF000""#, true),
        (r#"w:rsidR="hello""#, "", true),
        // The paragraph's others don't matter.
        (r#"w:rsidR="00CC0001""#, "", false),
        (r#"w:rsidR="aa0001""#, r#"w:rsidR="00AA0001""#, true),
    ] {
        let d = read(&format!(r#"<w:p w:rsidR="00CC0001" w:rsidRDefault="00DEF000">{}{}</w:p>"#, run(a), run(b)));
        assert_eq!(ends(para(&d, 0)), if joined { vec![2] } else { vec![1, 2] }, "{a} | {b}");
    }
}

#[test]
fn saving_keeps_ids() {
    let p = r#"<w:p w:rsidR="00CC0001" w:rsidRPr="00CC0002" w:rsidRDefault="00DEF000" w:rsidP="00CC0003">"#;
    let row = r#"<w:tr w:rsidR="00CC0004" w:rsidTr="00CC0005">"#;
    let (a, b) = (run(r#"w:rsidR="00AA0001" w:rsidRPr="00AA0002""#), run(r#"w:rsidDel="00AA0003""#));
    let d = read(&format!("{p}{a}{b}</w:p><w:tbl>{row}<w:tc>{p}{a}</w:p></w:tc></w:tr></w:tbl>"));
    let xml = saved(&d);
    assert_eq!(xml.matches(p).count(), 2, "{xml}");
    for part in [row, r#"<w:r w:rsidR="00AA0001" w:rsidRPr="00AA0002">"#, r#"<w:r w:rsidDel="00AA0003">"#] {
        assert!(xml.contains(part), "{part} in {xml}");
    }
}

#[test]
fn editing_keeps_ids() {
    let d = read(&format!(
        r#"<w:p w:rsidRDefault="00DEF001">{}{}</w:p><w:p w:rsidRDefault="00DEF002">{}{}</w:p>"#,
        run(r#"w:rsidR="00AA0001""#),
        run(""),
        run(""),
        run(r#"w:rsidR="00DEF001""#)
    ));
    let mut p = para(&d, 0).clone();
    // Text typed into a run is part of it.
    let props = p.runs[0].props.clone();
    p.insert_str(1, "yy", &props);
    assert_eq!(ends(&p), [3, 4]);
    let tail = p.split_off(2);
    assert_eq!((ends(&p), ends(&tail)), (vec![2], vec![1, 2]));
    p.append(&tail);
    assert_eq!(ends(&p), [3, 4]);
    // A run without an ID of its own means another one in another paragraph.
    p.append(para(&d, 1));
    assert_eq!(ends(&p), [3, 4, 5, 6]);
    assert_eq!(p.runs[3].sessions, p.runs[1].sessions);
}

/// Links and fields come out of saving as they were.
#[test]
fn saving_keeps_links_and_fields() {
    let mark = |c: &str| format!(r#"<w:r><w:fldChar w:fldCharType="{c}"/></w:r>"#);
    let instr = |s: &str| format!(r#"<w:r><w:instrText xml:space="preserve">{s}</w:instrText></w:r>"#);
    let x = r#"<w:r><w:t xml:space="preserve">x</w:t></w:r>"#;
    let start = |i: &str| mark("begin") + &instr(i) + &mark("separate");
    for body in [
        format!(r#"<w:hyperlink w:anchor="a" w:history="1">{x}</w:hyperlink>"#),
        format!(r#"<w:hyperlink w:anchor="a">{x}</w:hyperlink>"#),
        format!(r#"<w:hyperlink w:anchor="a" w:tooltip="a &amp; b" w:history="1">{x}</w:hyperlink>"#),
        format!(r#"<w:hyperlink w:anchor="a" w:tgtFrame="_blank">{x}<w:bookmarkStart w:id="0" w:name="m"/><w:bookmarkEnd w:id="0"/>{x}</w:hyperlink>"#),
        start(r#" HYPERLINK "http://a.test/" \o "tip" "#) + x + &mark("end"),
        start(" INDEX ") + x + "</w:p><w:p>" + x + &mark("end"),
        start(" MERGEFIELD a ") + x + "</w:p><w:p>" + x + &mark("end"),
        mark("begin") + &instr(" FORMCHECKBOX ") + &mark("end"),
        r#"<w:r><w:fldChar w:fldCharType="begin" w:fldLock="1"/></w:r>"#.to_owned() + &instr(" PAGE ") + &mark("separate") + x + &mark("end"),
    ] {
        let d = read(&format!("<w:p>{body}</w:p>"));
        let xml = saved(&d);
        assert!(xml.contains(&body), "{body}\nin {xml}");
        assert_eq!(saved(&docx::read(&docx::write(&d).unwrap()).unwrap()), xml);
    }
    // One beside the target of a link to elsewhere.
    let xml = saved(&read(&format!(r#"<w:p><w:hyperlink r:id="lnk" w:anchor="b" w:tooltip="t">{x}</w:hyperlink></w:p>"#)));
    assert!(xml.contains(r#" w:anchor="b" w:tooltip="t">"#), "{xml}");
    // Its relationship is missing.
    let xml = saved(&read(&format!(r#"<w:p><w:hyperlink r:id="gone" w:anchor="b">{x}</w:hyperlink></w:p>"#)));
    assert!(xml.contains(r#"<w:hyperlink w:anchor="b">"#), "{xml}");
}

/// Deleting one end of a field deletes the other, or the file would be broken.
#[test]
fn a_field_that_lost_an_end_is_saved_as_text() {
    let mark = |c: &str| format!(r#"<w:r><w:fldChar w:fldCharType="{c}"/></w:r>"#);
    let x = r#"<w:r><w:t xml:space="preserve">x</w:t></w:r>"#;
    let head = mark("begin") + "<w:r><w:instrText> INDEX </w:instrText></w:r>" + &mark("separate");
    let mut d = read(&format!("<w:p>{head}{x}</w:p><w:p>{x}</w:p><w:p>{x}{}</w:p>", mark("end")));
    d.body.pop();
    assert!(!saved(&d).contains("w:fldChar"));
}
