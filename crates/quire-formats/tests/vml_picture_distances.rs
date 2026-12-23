//! Text keeps 9pt from the sides of a floating VML picture that doesn't say how far, and none from
//! its top and bottom (measured in Word).
use std::io::{Cursor, Write};

use quire_model::{Inline, Story};

fn distances(style: &str) -> [i64; 4] {
    let xml = format!(
        r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:v="urn:schemas-microsoft-com:vml" xmlns:w10="urn:schemas-microsoft-com:office:word"><w:body><w:p><w:r><w:pict><v:shape style="position:absolute;margin-left:72pt;margin-top:34pt;width:76pt;height:49pt{style}"><v:imagedata r:id="a"/><w10:wrap type="tight"/></v:shape></w:pict></w:r></w:p></w:body></w:document>"#
    );
    let rels = r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="a" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="media/a.png"/></Relationships>"#;
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, data) in [("word/document.xml", xml.as_bytes()), ("word/_rels/document.xml.rels", rels.as_bytes()), ("word/media/a.png", b"\x89PNG\r\n\x1a\n")] {
        zip.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(data).unwrap();
    }
    let d = quire_formats::open(&zip.finish().unwrap().into_inner(), "a.docx").unwrap();
    let p = d.para(Story::Body, &[0]).unwrap();
    let Some(Inline::Image(i)) = p.objects.first() else { panic!("a picture, not {:?}", p.objects) };
    i.anchor.as_ref().unwrap().dist
}

#[test]
fn side_distances_default_to_9pt() {
    assert_eq!(distances(""), [0, 0, 114_300, 114_300]);
    assert_eq!(distances(";mso-wrap-distance-left:0;mso-wrap-distance-top:8.5pt"), [107_950, 0, 0, 114_300]);
}
