//! Groups that give their shapes' space no size, and references inside a table of contents saved
//! without a result. Measured in Word.
use std::io::{Cursor, Write};

use quire_model::{Document, Inline};

fn open(body: &str) -> Document {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    zip.start_file("word/document.xml", zip::write::SimpleFileOptions::default()).unwrap();
    let ns = r#"xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:wps="http://schemas.microsoft.com/office/word/2010/wordprocessingShape" xmlns:wpg="http://schemas.microsoft.com/office/word/2010/wordprocessingGroup""#;
    zip.write_all(format!("<w:document {ns}><w:body>{body}</w:body></w:document>").as_bytes()).unwrap();
    quire_formats::open(&zip.finish().unwrap().into_inner(), "a.docx").unwrap()
}

/// The place and size in points of a shape at 10, 10 of 20 by 10 points, in a group at 50, 10 of 100
/// by 30 points whose own space is `space` points.
fn shape(space: (u32, u32)) -> [f32; 4] {
    let e = |v: u32| v * 12700;
    let xf = |r: [u32; 4], more: String| {
        let [x, y, w, h] = r.map(e);
        format!(r#"<a:xfrm><a:off x="{x}" y="{y}"/><a:ext cx="{w}" cy="{h}"/>{more}</a:xfrm>"#)
    };
    let child = |(w, h)| format!(r#"<a:chOff x="0" y="0"/><a:chExt cx="{}" cy="{}"/>"#, e(w), e(h));
    let sp = format!(r#"<wps:wsp><wps:cNvSpPr/><wps:spPr>{}<a:prstGeom prst="rect"/></wps:spPr><wps:bodyPr/></wps:wsp>"#, xf([10, 10, 20, 10], String::new()));
    let inner = format!("<wpg:grpSp><wpg:cNvGrpSpPr/><wpg:grpSpPr>{}</wpg:grpSpPr>{sp}</wpg:grpSp>", xf([50, 10, 100, 30], child(space)));
    let group = format!("<wpg:wgp><wpg:cNvGrpSpPr/><wpg:grpSpPr>{}</wpg:grpSpPr>{inner}</wpg:wgp>", xf([0, 0, 200, 60], child((200, 60))));
    let d = open(&format!(r#"<w:p><w:r><w:drawing><wp:inline><wp:extent cx="{}" cy="{}"/><a:graphic><a:graphicData uri="http://schemas.microsoft.com/office/word/2010/wordprocessingGroup">{group}</a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p>"#, e(200), e(60)));
    let Inline::Shape(s) = &d.body[0].as_para().unwrap().objects[0] else { panic!() };
    let [x, y, w, h] = s.parts[0].rect;
    [x * 200.0, y * 60.0, w * 200.0, h * 60.0]
}

#[test]
fn a_group_space_without_a_size_is_not_scaled() {
    for (space, rect) in [((100, 30), [60.0, 20.0, 20.0, 10.0]), ((0, 0), [60.0, 20.0, 20.0, 10.0]), ((0, 60), [60.0, 15.0, 20.0, 5.0])] {
        let got = shape(space);
        assert!(got.iter().zip(rect).all(|(a, b)| (a - b).abs() < 0.01), "{space:?} {got:?}");
    }
}

#[test]
fn a_reference_in_a_table_of_contents_needs_no_result() {
    let mark = |kind: &str| format!(r#"<w:r><w:fldChar w:fldCharType="{kind}"/></w:r>"#);
    let code = |code: &str| format!("{}<w:r><w:instrText>{code}</w:instrText></w:r>", mark("begin"));
    let toc = |inner: &str| open(&format!("<w:p>{}{}{inner}{}</w:p>", code("TOC \\h"), mark("separate"), mark("end")));
    let d = toc(&format!("{}{}", code("PAGEREF gone \\h"), mark("end")));
    let p = d.body[0].as_para().unwrap();
    assert!(matches!(&p.objects[..], [Inline::Field(f)] if &*f.instr == "PAGEREF gone \\h" && f.result.is_empty()), "{:?}", p.objects);
    // Other fields without one stay out.
    let d = toc(&format!("{}{}", code("AUTHOR"), mark("end")));
    assert!(!d.body[0].as_para().unwrap().objects.iter().any(|o| matches!(o, Inline::Field(_))));
}
