//! A DrawingML group without a size of its children along an axis doesn't scale them there, and a
//! `PAGEREF` without a result in a contents list is still refreshed (measured in Word).
use std::io::{Cursor, Write};

use quire_model::{Document, Inline, Story};

fn open(body: &str) -> Document {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    zip.start_file("word/document.xml", zip::write::SimpleFileOptions::default()).unwrap();
    write!(zip, r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:wps="http://schemas.microsoft.com/office/word/2010/wordprocessingShape" xmlns:wpg="http://schemas.microsoft.com/office/word/2010/wordprocessingGroup"><w:body><w:p>{body}</w:p></w:body></w:document>"#).unwrap();
    quire_formats::open(&zip.finish().unwrap().into_inner(), "a.docx").unwrap()
}

/// Where a 60 by 20 shape at (10, 5) goes in a group of 100 by 60 with this child space, in one of
/// 200 by 100 that isn't scaled.
fn child([ox, oy, cx, cy]: [i32; 4]) -> [f32; 4] {
    let size = |x: i32, y: i32, w: i32, h: i32| format!(r#"<a:off x="{x}000" y="{y}000"/><a:ext cx="{w}000" cy="{h}000"/>"#);
    let group = |tag: &str, w, h, [ox, oy, cx, cy]: [i32; 4], inner: String| {
        format!(r#"<wpg:{tag}><wpg:cNvGrpSpPr/><wpg:grpSpPr><a:xfrm>{}<a:chOff x="{ox}000" y="{oy}000"/><a:chExt cx="{cx}000" cy="{cy}000"/></a:xfrm></wpg:grpSpPr>{inner}</wpg:{tag}>"#, size(0, 0, w, h))
    };
    let shape = |x, y, w, h| format!(r#"<wps:wsp><wps:cNvSpPr/><wps:spPr><a:xfrm>{}</a:xfrm><a:prstGeom prst="rect"/></wps:spPr><wps:bodyPr/></wps:wsp>"#, size(x, y, w, h));
    // (The first shape fills the outer group.)
    let all = group("wgp", 200, 100, [0, 0, 200, 100], shape(0, 0, 200, 100) + &group("grpSp", 100, 60, [ox, oy, cx, cy], shape(10, 5, 60, 20)));
    let d = open(&format!(r#"<w:r><w:drawing><wp:inline><wp:extent cx="200000" cy="100000"/><wp:docPr id="1" name="g"/><a:graphic><a:graphicData uri="http://schemas.microsoft.com/office/word/2010/wordprocessingGroup">{all}</a:graphicData></a:graphic></wp:inline></w:drawing></w:r>"#));
    let Inline::Shape(d) = &d.para(Story::Body, &[0]).unwrap().objects[0] else { panic!() };
    let [x, y, w, h] = d.parts[1].rect;
    [x * 200.0, y * 100.0, w * 200.0, h * 100.0].map(f32::round)
}

#[test]
fn children_without_a_size_are_not_scaled() {
    assert_eq!(child([0, 0, 0, 0]), [10.0, 5.0, 60.0, 20.0]);
    assert_eq!(child([10, 5, 0, 0]), [0.0, 0.0, 60.0, 20.0]);
    assert_eq!(child([0, 0, 200, 0]), [5.0, 5.0, 30.0, 20.0]);
    assert_eq!(child([0, 0, 0, 120]), [10.0, 3.0, 60.0, 10.0]);
}

#[test]
fn a_page_reference_in_a_contents_list_needs_no_result() {
    let mark = |t: &str| format!(r#"<w:r><w:fldChar w:fldCharType="{t}"/></w:r>"#);
    let code = |t: &str| format!("<w:r><w:instrText>{t}</w:instrText></w:r>");
    let list = |inner: &str| {
        let d = open(&[mark("begin"), code("TOC \\h"), mark("separate"), format!(r#"<w:hyperlink w:anchor="x">{}{}{}</w:hyperlink>"#, mark("begin"), code(inner), mark("end")), mark("end")].concat());
        d.para(Story::Body, &[0]).unwrap().objects.iter().filter_map(|o| if let Inline::Field(f) = o { Some(f.instr.to_string()) } else { None }).collect::<Vec<_>>()
    };
    assert_eq!(list("PAGEREF x \\h"), ["PAGEREF x \\h"]);
    assert!(list("TC x").is_empty());
}
