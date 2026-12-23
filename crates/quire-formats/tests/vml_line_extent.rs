//! An upright or level VML line has no width or height of its own, as in Word.
use std::io::{Cursor, Write};

use quire_model::{Inline, Story};

#[test]
fn upright_and_level_lines_stay_so() {
    let size = |to: &str| {
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        zip.start_file("word/document.xml", zip::write::SimpleFileOptions::default()).unwrap();
        let xml = format!(r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:v="urn:schemas-microsoft-com:vml"><w:body><w:p><w:r><w:pict><v:line style="position:absolute" from="10pt,20pt" to="{to}"/></w:pict></w:r></w:p></w:body></w:document>"#);
        zip.write_all(xml.as_bytes()).unwrap();
        let doc = quire_formats::open(&zip.finish().unwrap().into_inner(), "a.docx").unwrap();
        let Inline::Shape(line) = &doc.para(Story::Body, &[0]).unwrap().objects[0] else { panic!("expected a line") };
        (line.cx, line.cy)
    };
    assert_eq!(size("10pt,220pt"), (0, 2_540_000));
    assert_eq!(size("210pt,20pt"), (2_540_000, 0));
}
