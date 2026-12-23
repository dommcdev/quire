//! `w:shd` patterns show as their share of `w:color` over `w:fill` (measured in Word), and stay in
//! the file.
use std::io::{Cursor, Read, Write};
use std::sync::Arc;

use quire_formats::SaveFormat;
use quire_model::*;

fn doc(shd: &str) -> Document {
    let xml = format!(
        r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:tbl><w:tblPr/><w:tblGrid><w:gridCol w:w="1000"/></w:tblGrid><w:tr><w:tc><w:tcPr>{shd}</w:tcPr><w:p/></w:tc></w:tr></w:tbl><w:p><w:pPr>{shd}</w:pPr><w:r><w:rPr>{shd}</w:rPr><w:t>a</w:t></w:r></w:p></w:body></w:document>"#
    );
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    zip.start_file("word/document.xml", zip::write::SimpleFileOptions::default()).unwrap();
    zip.write_all(xml.as_bytes()).unwrap();
    quire_formats::open(&zip.finish().unwrap().into_inner(), "a.docx").unwrap()
}

/// The shading of the cell, the paragraph and the run.
fn shadings(d: &Document) -> (Option<Option<Rgb>>, Option<Option<Rgb>>, Option<Rgb>) {
    let (Block::Table(t), Block::Para(p)) = (&d.body[0], &d.body[1]) else { panic!("a table and a paragraph") };
    (t.rows[0].cells[0].props.shading, p.props.shading, p.runs[0].props.shading)
}

fn shd(val: &str, color: &str, fill: &str) -> String {
    format!(r#"<w:shd w:val="{val}" w:color="{color}" w:fill="{fill}"/>"#)
}

#[test]
fn patterns_mix_their_colors() {
    for (val, color, fill, want) in [
        ("clear", "auto", "FFFF00", Some(0xFFFF00)),
        ("clear", "auto", "auto", None),
        ("clear", "FF0000", "auto", Some(0xFFFFFF)),
        ("solid", "FF0000", "00FF00", Some(0xFF0000)),
        ("solid", "auto", "FFFF00", Some(0x000000)),
        ("pct15", "auto", "auto", Some(0xD9D9D9)),
        ("pct15", "FF0000", "auto", Some(0xFFD9D9)),
        ("pct12", "auto", "auto", Some(0xDFDFDF)),
        ("pct50", "auto", "FFFF00", Some(0x808000)),
        ("diagCross", "auto", "auto", Some(0x404040)),
    ] {
        let want = want.map(Rgb);
        assert_eq!(shadings(&doc(&shd(val, color, fill))), (Some(want), Some(want), want), "{val} {color} {fill}");
    }
    assert_eq!(shadings(&doc(&shd("nil", "auto", "FFFF00"))), (None, None, None));
}

fn saved(d: &Document) -> String {
    let bytes = quire_formats::save(d, SaveFormat::Docx).unwrap();
    let mut out = String::new();
    zip::ZipArchive::new(Cursor::new(bytes)).unwrap().by_name("word/document.xml").unwrap().read_to_string(&mut out).unwrap();
    out
}

#[test]
fn patterns_stay_in_the_file_until_changed() {
    for shd in [shd("pct15", "FF0000", "auto"), shd("nil", "auto", "FFFF00"), shd("clear", "auto", "FFFF00")] {
        let xml = saved(&doc(&shd));
        assert_eq!((xml.matches("<w:shd").count(), xml.matches(&shd).count()), (3, 3), "{xml}");
    }
    let mut d = doc(&shd("pct15", "FF0000", "auto"));
    let Block::Table(t) = &mut d.body[0] else { panic!("a table") };
    Arc::make_mut(t).rows[0].cells[0].props.shading = Some(Some(Rgb(0x00FF00)));
    let Block::Para(p) = &mut d.body[1] else { panic!("a paragraph") };
    Arc::make_mut(p).props.shading = None;
    let xml = saved(&d);
    assert_eq!((xml.matches("<w:shd").count(), xml.matches("pct15").count(), xml.matches("00FF00").count()), (2, 1, 1), "{xml}");
}
