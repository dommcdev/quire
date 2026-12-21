use quire_model::{Block, Inline};
use std::io::{Cursor, Write};

#[test]
fn locked_canvas_places_nested_shapes_relative_to_child_origin() {
    // Word's 312.375 pt canvas: yellow ellipse starts 136.5 pt from its left edge.
    let xml = r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"
        xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing"
        xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"
        xmlns:lc="http://schemas.openxmlformats.org/drawingml/2006/lockedCanvas">
        <w:body><w:p><w:r><w:drawing><wp:inline><wp:extent cx="3967162" cy="3490700"/>
        <a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/lockedCanvas">
        <lc:lockedCanvas><a:grpSpPr><a:xfrm><a:chOff x="285720" y="357166"/>
        <a:chExt cx="3967162" cy="3490700"/></a:xfrm></a:grpSpPr>
        <a:grpSp><a:grpSpPr><a:xfrm><a:off x="285720" y="357166"/><a:ext cx="3967162" cy="3490700"/>
        <a:chOff x="533400" y="438366"/><a:chExt cx="3028950" cy="2714409"/></a:xfrm></a:grpSpPr>
        <a:sp><a:spPr><a:xfrm><a:off x="1857375" y="628650"/><a:ext cx="1704975" cy="1666875"/></a:xfrm>
        <a:prstGeom prst="ellipse"/><a:solidFill><a:srgbClr val="FFFF66"/></a:solidFill></a:spPr></a:sp>
        </a:grpSp></lc:lockedCanvas></a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p>
        </w:body></w:document>"#;
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    zip.start_file(
        "word/document.xml",
        zip::write::SimpleFileOptions::default(),
    )
    .unwrap();
    zip.write_all(xml.as_bytes()).unwrap();
    let doc = quire_formats::docx::read(&zip.finish().unwrap().into_inner()).unwrap();
    let Block::Para(p) = &doc.body[0] else {
        panic!()
    };
    let Inline::Shape(d) = &p.objects[0] else {
        panic!()
    };
    assert_eq!(d.parts[0].fill, Some(0xffff66ff));
    assert!((d.parts[0].rect[0] * 312.375 - 136.5).abs() < 0.1);
}
