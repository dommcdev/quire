//! VML shapes without a width or height, or with a negative one, and their arrows (measured in
//! Word).
use std::io::{Cursor, Write};

use quire_model::*;

fn shape(style: &str, inner: &str) -> Option<Drawing> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, xml) in [
        ("[Content_Types].xml", r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>"#.to_owned()),
        ("_rels/.rels", r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#.to_owned()),
        ("word/document.xml", format!(r##"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:v="urn:schemas-microsoft-com:vml" xmlns:o="urn:schemas-microsoft-com:office:office"><w:body><w:p><w:r><w:pict><v:shapetype id="_x0000_t32" coordsize="21600,21600" o:spt="32" path="m,l21600,21600e" filled="f"/><v:shape type="#_x0000_t32" style="position:absolute;margin-left:100pt;margin-top:50pt;{style}">{inner}</v:shape></w:pict></w:r></w:p></w:body></w:document>"##)),
    ] {
        zip.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(xml.as_bytes()).unwrap();
    }
    let doc = quire_formats::docx::read(&zip.finish().unwrap().into_inner()).unwrap();
    match doc.body[0].as_para().unwrap().objects.first()? {
        Inline::Shape(d) => Some((**d).clone()),
        _ => None,
    }
}

#[test]
fn sizes() {
    let at = |style: &str| {
        let d = shape(style, "").unwrap();
        let (a, p) = (d.anchor.unwrap(), &d.parts[0]);
        ([a.x, a.y, d.cx, d.cy].map(|v| units::emu_to_pt(v).round() as i32), p.flip_h, p.flip_v)
    };
    assert_eq!(at("width:0;height:60pt"), ([100, 50, 0, 60], false, false));
    assert_eq!(at("width:60pt;height:0"), ([100, 50, 60, 0], false, false));
    assert_eq!(at("width:60pt;height:-40pt"), ([100, 10, 60, 40], false, true));
    assert_eq!(at("width:-60pt;height:40pt"), ([40, 50, 60, 40], true, false));
    assert_eq!(at("height:40pt"), ([100, 50, 50, 40], false, false));
    assert!(shape("width:0;height:0", "").is_none());
}

#[test]
fn arrows() {
    let part = |stroke: &str| shape("width:0;height:60pt", stroke).unwrap().parts.remove(0);
    let p = part(r#"<v:stroke startarrow="classic" endarrow="block" endarrowwidth="wide" endarrowlength="short"/>"#);
    assert_eq!((p.effects.head_end, p.effects.tail_end, p.line_w), (ArrowEnd::Stealth, ArrowEnd::Triangle, 1.0));
    assert_eq!((p.effects.head_size, p.effects.tail_size), (ArrowSize::default(), ArrowSize { len: 0, width: 2 }));
    assert_eq!(part("<v:stroke/>").line_w, 0.75);
}
