//! A DrawingML group is as big as its own `a:ext`, whatever the `wp:extent` around it says; that
//! one is the room it's given (measured in Word).
use std::io::{Cursor, Write};

use quire_model::{Inline, Story};

#[test]
fn a_group_is_as_big_as_it_says_itself() {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    zip.start_file("word/document.xml", zip::write::SimpleFileOptions::default()).unwrap();
    write!(zip, r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:wps="http://schemas.microsoft.com/office/word/2010/wordprocessingShape" xmlns:wpg="http://schemas.microsoft.com/office/word/2010/wordprocessingGroup"><w:body><w:p><w:r><w:drawing><wp:inline><wp:extent cx="800000" cy="400000"/><wp:docPr id="1" name="g"/><a:graphic><a:graphicData uri="http://schemas.microsoft.com/office/word/2010/wordprocessingGroup"><wpg:wgp><wpg:cNvGrpSpPr/><wpg:grpSpPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="1000000" cy="200000"/><a:chOff x="0" y="0"/><a:chExt cx="100" cy="100"/></a:xfrm></wpg:grpSpPr><wps:wsp><wps:cNvPr id="2" name="s"/><wps:cNvSpPr/><wps:spPr><a:xfrm><a:off x="20" y="0"/><a:ext cx="80" cy="100"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></wps:spPr><wps:bodyPr/></wps:wsp></wpg:wgp></a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p></w:body></w:document>"#).unwrap();
    let doc = quire_formats::open(&zip.finish().unwrap().into_inner(), "a.docx").unwrap();
    let Inline::Shape(d) = &doc.para(Story::Body, &[0]).unwrap().objects[0] else { panic!() };
    assert_eq!((d.cx, d.cy), (800_000, 400_000));
    let r = d.parts[0].rect;
    assert!(r.iter().zip([0.25, 0.0, 1.0, 0.5]).all(|(a, b)| (a - b).abs() < 1e-4), "{r:?}");
}
