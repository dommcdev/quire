//! Word keeps text and cell edges clear of a floating VML shape's outline: the half outside its box,
//! in whole pixels of 0.75pt.

use std::io::{Cursor, Write};

use quire_model::{Inline, Story};

fn pad(attrs: &str, wrap: &str) -> [f32; 4] {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    zip.start_file("word/document.xml", zip::write::SimpleFileOptions::default()).unwrap();
    let xml = format!(
        r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:v="urn:schemas-microsoft-com:vml" xmlns:w10="urn:schemas-microsoft-com:office:word"><w:body><w:p><w:r><w:pict>
        <v:rect style="position:absolute;width:200pt;height:30pt" {attrs}>{wrap}</v:rect></w:pict></w:r></w:p></w:body></w:document>"#
    );
    zip.write_all(xml.as_bytes()).unwrap();
    let doc = quire_formats::open(&zip.finish().unwrap().into_inner(), "a.docx").unwrap();
    let Inline::Shape(d) = &doc.para(Story::Body, &[0]).unwrap().objects[0] else { panic!("a shape") };
    d.pad
}

#[test]
fn wrapped_vml_shapes_keep_room_for_their_outline() {
    let square = r#"<w10:wrap type="square"/>"#;
    for (weight, room) in [("0.25pt", 0.75), ("0.75pt", 0.75), ("1.5pt", 0.75), ("3pt", 1.5), ("6pt", 3.0)] {
        assert_eq!(pad(&format!(r#"strokeweight="{weight}""#), square), [room; 4], "{weight}");
    }
    assert_eq!(pad(r#"stroked="f""#, square), [0.0; 4]);
    assert_eq!(pad(r#"strokeweight="6pt""#, ""), [0.0; 4], "in front of the text");
}
