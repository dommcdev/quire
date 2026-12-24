//! A `w:pict` that only defines shape types is nothing on the page (measured in Word), but it's kept
//! for the shapes that go by them.
use std::io::{Cursor, Read, Write};

use quire_model::Story;

const TYPE: &str = r#"<v:shapetype id="t1" coordsize="21600,21600" path="m,l,21600r21600,l21600,xe"/>"#;

#[test]
fn shape_types_alone_take_no_room() {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    zip.start_file("word/document.xml", zip::write::SimpleFileOptions::default()).unwrap();
    write!(zip, r##"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:v="urn:schemas-microsoft-com:vml" xmlns:o="urn:schemas-microsoft-com:office:office"><w:body><w:p><w:r><w:rPr><w:b/></w:rPr><w:pict>{TYPE}</w:pict></w:r><w:r><w:t>a</w:t></w:r><w:r><w:pict><v:shape id="s" type="#t1" style="width:50pt;height:20pt" fillcolor="red"/></w:pict></w:r></w:p></w:body></w:document>"##).unwrap();
    let d = quire_formats::open(&zip.finish().unwrap().into_inner(), "a.docx").unwrap();
    let p = d.para(Story::Body, &[0]).unwrap();
    assert_eq!(p.objects.len(), 1, "{:?}", p.objects);
    assert!(p.text.starts_with('a'));

    let saved = quire_formats::save(&d, quire_formats::SaveFormat::Docx).unwrap();
    let mut xml = String::new();
    zip::ZipArchive::new(Cursor::new(saved)).unwrap().by_name("word/document.xml").unwrap().read_to_string(&mut xml).unwrap();
    let at = xml.find("<v:shapetype").unwrap();
    assert!(xml[..at].ends_with("<w:r><w:rPr><w:b/></w:rPr><w:pict>"), "{xml}");
    assert!(xml.find("<w:t").unwrap() > at);
}
