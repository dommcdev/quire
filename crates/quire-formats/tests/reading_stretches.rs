//! Word joins neighbouring runs of the same formatting, but not where one of the stretches of about
//! 512 characters it reads a document in ends (measured in Word). What each thing counts as there is
//! what moved the first end, 508, in the lab's `seams*.py`.

use std::io::Write;

use quire_formats::docx;
use quire_model::{Block, Document};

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
    docx::read(&z.finish().unwrap().into_inner()).unwrap()
}

fn field(mark: &str) -> String {
    format!(r#"<w:r><w:fldChar w:fldCharType="{mark}"/></w:r>"#)
}

fn instr(s: &str) -> String {
    format!(r#"<w:r><w:instrText xml:space="preserve">{s}</w:instrText></w:r>"#)
}

/// A run for each of `n` letters.
fn letters(n: usize) -> String {
    "<w:r><w:t>x</w:t></w:r>".repeat(n)
}

/// Where the runs of the last paragraph start, after the first.
fn starts(d: &Document) -> Vec<u32> {
    let Some(Block::Para(p)) = d.body.last() else { panic!() };
    p.runs[..p.runs.len() - 1].iter().map(|r| r.end).collect()
}

#[test]
fn runs_stay_apart_where_a_stretch_starts() {
    let para = |s: &str| format!("<w:p>{s}</w:p>");
    assert_eq!(starts(&read(&para(&letters(1300)))), [508, 1020]);
    // Runs aren't cut themselves.
    let long = format!("<w:r><w:t>{}</w:t></w:r>", "x".repeat(300));
    assert_eq!(starts(&read(&para(&long.repeat(4)))), [300, 600, 900]);
    // The marks of paragraphs, cells and rows count.
    assert_eq!(starts(&read(&(para(&letters(50)).repeat(6) + &para(&letters(1200))))), [202, 714]);
    let cell = |s| format!("<w:tc>{}</w:tc>", para(s));
    let table = format!("<w:tbl><w:tr>{}{}</w:tr></w:tbl>", cell(&letters(1)), cell(&letters(1)));
    assert_eq!(starts(&read(&(table + &para(&letters(1200))))), [501, 1013]);
}

#[test]
fn what_things_count_as() {
    let field = |c: &str| format!(r#"<w:r><w:fldChar w:fldCharType="{c}"/></w:r>"#);
    let page = field("begin") + r#"<w:r><w:instrText xml:space="preserve"> PAGE </w:instrText></w:r>"# + &field("separate") + &letters(1) + &field("end");
    for (what, len) in [
        ("<w:r><w:tab/></w:r>".to_owned(), 1),
        ("<w:r><w:softHyphen/></w:r>".to_owned(), 1),
        ("<w:r><w:t>\u{1F600}</w:t></w:r>".to_owned(), 2),
        (r#"<w:bookmarkStart w:id="1" w:name="a"/><w:bookmarkEnd w:id="1"/>"#.to_owned(), 0),
        (page, 10),
        (format!(r#"<w:fldSimple w:instr=" PAGE ">{}</w:fldSimple>"#, letters(1)), 10),
        (format!("<w:sdt><w:sdtContent>{}</w:sdtContent></w:sdt>", letters(5)), 7),
        (format!(r#"<w:hyperlink w:anchor="a" w:history="1">{}</w:hyperlink>"#, letters(5)), 25),
        (format!(r#"<w:hyperlink r:id="lnk" w:history="1">{}</w:hyperlink>"#, letters(5)), 35),
        (format!(r#"<w:hyperlink r:id="lnk">{}</w:hyperlink>"#, letters(5)), 38),
        (format!(r#"<w:hyperlink r:id="lnk" w:history="1" w:tooltip="tip">{}</w:hyperlink>"#, letters(5)), 44),
        (format!(r#"<w:hyperlink r:id="lnk" w:history="1" w:tgtFrame="_top">{}</w:hyperlink>"#, letters(5)), 45),
    ] {
        let d = read(&format!("<w:p>{}{what}{}</w:p>", letters(100), letters(1200)));
        let Some(Block::Para(p)) = d.body.last() else { panic!() };
        // From the end, as fields and such are shorter in the text.
        let left = |at: u32| p.text[at as usize..].chars().count();
        let ends: Vec<usize> = starts(&d).into_iter().map(left).filter(|&n| n < 1190).collect();
        assert_eq!(ends, [1300 + len - 508, 1300 + len - 1020], "{what}");
    }
}

#[test]
fn a_saved_document_has_the_same_stretches() {
    let d = read(&format!("<w:p>{}</w:p><w:p>{}</w:p>", letters(700), letters(1300)));
    let again = docx::read(&docx::write(&d).unwrap()).unwrap();
    assert_eq!(starts(&d), starts(&again));
    // A field within another's result counts too.
    let nested = field("begin") + &instr(" IF 1 = 1 ") + &field("separate") + &field("begin") + &instr(" PAGE ") + &field("separate") + &letters(1) + &field("end") + &field("end");
    let d = read(&format!("<w:p>{nested}</w:p><w:p>{}</w:p>", letters(1200)));
    let again = docx::read(&docx::write(&d).unwrap()).unwrap();
    assert_eq!(starts(&d), [484, 996]);
    assert_eq!(starts(&d), starts(&again));
    // So does a stretch that starts right after a bookmark (Word cuts there in three real documents).
    let d = read(&format!(r#"<w:p>{}<w:bookmarkStart w:id="1" w:name="a"/>{}<w:bookmarkEnd w:id="1"/></w:p>"#, letters(508), letters(700)));
    assert_eq!(starts(&d), [508, 1020]);
    let again = docx::read(&docx::write(&d).unwrap()).unwrap();
    assert_eq!(starts(&d), starts(&again));
}

/// Where saving changes a length, no run is kept apart, so that a document looks the
/// same when it's opened again.
#[test]
fn nothing_is_counted_past_what_saving_changes() {
    for what in [
        field("begin") + &instr(r#" HYPERLINK "http://a.test/" "#) + &field("separate") + &letters(1) + "</w:p><w:p>" + &letters(1) + &field("end"),
    ] {
        let d = read(&format!("<w:p>{what}</w:p><w:p>{}</w:p>", letters(1200)));
        assert_eq!(starts(&d), [0; 0], "{what}");
    }
}
