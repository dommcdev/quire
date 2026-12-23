//! Custom outlines whose points are named values, and symbols written as their private codes
//! (measured in Word).
use quire_model::{Block, Geom, Inline, NumberFormatKind};
use std::io::{Cursor, Write};

fn document(body: &str) -> quire_model::Document {
    let xml = format!(r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" xmlns:wps="http://schemas.microsoft.com/office/word/2010/wordprocessingShape"><w:body>{body}</w:body></w:document>"#);
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    zip.start_file("word/document.xml", zip::write::SimpleFileOptions::default()).unwrap();
    zip.write_all(xml.as_bytes()).unwrap();
    quire_formats::docx::read(&zip.finish().unwrap().into_inner()).unwrap()
}

#[test]
fn points_of_custom_shapes_are_worked_out() {
    let doc = document(
        r#"<w:p><w:r><w:drawing><wp:inline><wp:extent cx="1000" cy="500"/><wp:docPr id="1" name="s"/><a:graphic><a:graphicData uri="http://schemas.microsoft.com/office/word/2010/wordprocessingShape"><wps:wsp><wps:cNvSpPr/><wps:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="1000" cy="500"/></a:xfrm><a:custGeom><a:avLst><a:gd name="adj" fmla="val 25000"/></a:avLst><a:gdLst><a:gd name="x" fmla="*/ w adj 100000"/><a:gd name="y" fmla="+- b 0 x"/></a:gdLst><a:pathLst><a:path><a:moveTo><a:pt x="l" y="t"/></a:moveTo><a:lnTo><a:pt x="x" y="y"/></a:lnTo><a:lnTo><a:pt x="hc" y="400"/></a:lnTo></a:path></a:pathLst></a:custGeom></wps:spPr><wps:bodyPr/></wps:wsp></a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p>"#,
    );
    let Block::Para(p) = &doc.body[0] else { panic!() };
    let Inline::Shape(s) = &p.objects[0] else { panic!() };
    let Geom::Paths(paths) = &s.parts[0].geom else { panic!() };
    assert_eq!((paths[0].0, paths[0].1), (1000.0, 500.0));
    let numbers: Vec<f32> = paths[0].2.split(|c: char| !c.is_ascii_digit() && c != '.').filter_map(|n| n.parse().ok()).collect();
    assert_eq!(numbers, [0.0, 0.0, 250.0, 250.0, 500.0, 400.0]);
}

#[test]
fn private_codes_in_a_symbol_font_are_its_symbols() {
    let run = |font: &str| format!(r#"<w:r><w:rPr><w:rFonts w:ascii="{font}" w:hAnsi="{font}"/></w:rPr><w:t>&#xF0CE;</w:t></w:r>"#);
    let doc = document(&format!("<w:p>{}{}</w:p>", run("Symbol"), run("Arial")));
    let Block::Para(p) = &doc.body[0] else { panic!() };
    assert_eq!(&*p.text, "∈\u{F0CE}");
}

#[test]
fn sections_whose_page_numbers_have_no_format_stay_so() {
    let doc = document(r#"<w:p/><w:sectPr><w:pgNumType w:fmt="none"/></w:sectPr>"#);
    assert_eq!(doc.final_section.page_num_format, NumberFormatKind::None);
    let again = quire_formats::docx::read(&quire_formats::docx::write(&doc).unwrap()).unwrap();
    assert_eq!(again.final_section.page_num_format, NumberFormatKind::None);
}
