//! What a VML text box's `inset` leaves around its text. Measured in Word.
use std::io::{Cursor, Write};

use quire_model::{Inline, Story};

fn insets(inset: &str) -> [f32; 4] {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let xml = format!(
        r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:v="urn:schemas-microsoft-com:vml">
        <w:body><w:p><w:r><w:pict><v:rect id="r" style="position:absolute;width:180pt;height:85pt"><v:textbox inset="{inset}">
        <w:txbxContent><w:p/></w:txbxContent></v:textbox></v:rect></w:pict></w:r></w:p></w:body></w:document>"#
    );
    zip.start_file("word/document.xml", zip::write::SimpleFileOptions::default()).unwrap();
    zip.write_all(xml.as_bytes()).unwrap();
    let doc = quire_formats::open(&zip.finish().unwrap().into_inner(), "a.docx").unwrap();
    let Inline::Shape(sh) = &doc.para(Story::Body, &[0]).unwrap().objects[0] else { panic!("expected a shape") };
    sh.parts[0].insets
}

#[test]
fn a_side_left_out_keeps_its_default() {
    assert_eq!(insets("1in,.5in,1in,.5in"), [72.0, 36.0, 72.0, 36.0]);
    assert_eq!(insets("1in,7.2pt,,7.2pt"), [72.0, 7.2, 7.2, 7.2]);
    assert_eq!(insets("1in"), [72.0, 3.6, 7.2, 3.6]);
    assert_eq!(insets(",.5in"), [7.2, 36.0, 7.2, 3.6]);
    assert_eq!(insets(",,,"), [7.2, 3.6, 7.2, 3.6]);
}

#[test]
fn separators_and_units() {
    assert_eq!(insets("1in .5in 1in .5in"), [72.0, 36.0, 72.0, 36.0]);
    assert_eq!(insets("1in;.5in;0;0"), [72.0, 36.0, 0.0, 0.0]);
    assert_eq!(insets("1in,.5in,1in,.5in,9pt"), [72.0, 36.0, 72.0, 36.0]);
    assert_eq!(insets("457200,228600,0,0"), [36.0, 18.0, 0.0, 0.0]);
}
