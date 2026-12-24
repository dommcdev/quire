//! A group whose own space has no size keeps its shapes at their real size, even in a group that is
//! scaled (measured in Word).
use std::io::{Cursor, Write};

use quire_model::Inline;

#[test]
fn shapes_keep_their_real_size_in_a_scaled_group() {
    // The outer group is half as large as its space.
    let xf = |r: [i32; 4], more: &str| format!(r#"<a:xfrm><a:off x="{}000" y="{}000"/><a:ext cx="{}000" cy="{}000"/>{more}</a:xfrm>"#, r[0], r[1], r[2], r[3]);
    let shape = format!(r#"<wps:wsp><wps:cNvSpPr/><wps:spPr>{}<a:prstGeom prst="rect"/></wps:spPr><wps:bodyPr/></wps:wsp>"#, xf([10, 5, 60, 20], ""));
    let inner = format!("<wpg:grpSp><wpg:cNvGrpSpPr/><wpg:grpSpPr>{}</wpg:grpSpPr>{shape}</wpg:grpSp>", xf([0, 0, 200, 100], r#"<a:chOff x="0" y="0"/><a:chExt cx="0" cy="0"/>"#));
    let outer = format!("<wpg:wgp><wpg:cNvGrpSpPr/><wpg:grpSpPr>{}</wpg:grpSpPr>{inner}</wpg:wgp>", xf([0, 0, 200, 100], r#"<a:chOff x="0" y="0"/><a:chExt cx="400000" cy="200000"/>"#));
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    zip.start_file("word/document.xml", zip::write::SimpleFileOptions::default()).unwrap();
    write!(zip, r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:wps="http://schemas.microsoft.com/office/word/2010/wordprocessingShape" xmlns:wpg="http://schemas.microsoft.com/office/word/2010/wordprocessingGroup"><w:body><w:p><w:r><w:drawing><wp:inline><wp:extent cx="200000" cy="100000"/><wp:docPr id="1" name="g"/><a:graphic><a:graphicData uri="http://schemas.microsoft.com/office/word/2010/wordprocessingGroup">{outer}</a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p></w:body></w:document>"#).unwrap();
    let d = quire_formats::open(&zip.finish().unwrap().into_inner(), "a.docx").unwrap();
    let Inline::Shape(s) = &d.body[0].as_para().unwrap().objects[0] else { panic!() };
    let [x, y, w, h] = s.parts[0].rect;
    assert_eq!([x * 200.0, y * 100.0, w * 200.0, h * 100.0].map(f32::round), [10.0, 5.0, 60.0, 20.0]);
}
