//! `w:sym` keeps its font and is saved as it was; the font table's families and character sets are
//! read, and saved when there was no DOCX font table.
use std::io::{Cursor, Read, Write};
use std::sync::Arc;

use quire_formats::{SaveFormat, open, save};
use quire_model::{Document, FontRef, ListedFont, Story};

fn part(docx: &[u8], name: &str) -> String {
    let mut s = String::new();
    zip::ZipArchive::new(Cursor::new(docx)).unwrap().by_name(name).unwrap().read_to_string(&mut s).unwrap();
    s
}

#[test]
fn a_symbol_goes_back_out_as_one() {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    zip.start_file("word/document.xml", zip::write::SimpleFileOptions::default()).unwrap();
    zip.write_all(br#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p><w:r><w:t>a</w:t></w:r><w:r><w:sym w:font="Symbol" w:char="F024"/></w:r></w:p></w:body></w:document>"#).unwrap();
    let doc = open(&zip.finish().unwrap().into_inner(), "a.docx").unwrap();
    let p = doc.para(Story::Body, &[0]).unwrap();
    assert_eq!(p.plain_text(), "a\u{2203}");
    assert!(matches!(&p.runs[1].props.fonts.ascii, Some(FontRef::Name(n)) if &**n == "Symbol"));
    let saved = save(&doc, SaveFormat::Docx).unwrap();
    assert!(part(&saved, "word/document.xml").contains(r#"<w:sym w:font="Symbol" w:char="F024"/>"#));
}

#[test]
fn listed_fonts_are_saved() {
    let fonts = vec![ListedFont { name: "Geneva".into(), roman: false, charset: 0 }, ListedFont { name: "Zzq".into(), roman: true, charset: 0x86 }];
    let doc = Document { listed_fonts: Arc::new(fonts.clone()), ..Default::default() };
    let saved = save(&doc, SaveFormat::Docx).unwrap();
    assert_eq!(*open(&saved, "a.docx").unwrap().listed_fonts, fonts);
}
