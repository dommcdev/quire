use quire_model::{Block, Image, Inline, LineDash};
use std::io::{Cursor, Write};

fn picture(line: &str) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let doc = format!(
        r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"
            xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"
            xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing"
            xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"
            xmlns:pic="http://schemas.openxmlformats.org/drawingml/2006/picture">
          <w:body><w:p><w:r><w:drawing><wp:inline><wp:extent cx="762000" cy="508000"/><wp:docPr id="1" name="P"/>
            <a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture"><pic:pic>
              <pic:nvPicPr><pic:cNvPr id="0" name="p.png"/><pic:cNvPicPr/></pic:nvPicPr>
              <pic:blipFill><a:blip r:embed="rId1"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill>
              <pic:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="762000" cy="508000"/></a:xfrm><a:prstGeom prst="rect"/>{line}</pic:spPr>
            </pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p></w:body></w:document>"#
    );
    for (name, data) in [
        ("[Content_Types].xml", br#"<Types><Default Extension="xml" ContentType="application/xml"/><Default Extension="png" ContentType="image/png"/></Types>"#.as_slice()),
        ("word/_rels/document.xml.rels", br#"<Relationships><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="media/image1.png"/></Relationships>"#),
        ("word/document.xml", doc.as_bytes()),
        ("word/media/image1.png", b""),
    ] {
        zip.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(data).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

fn image(bytes: &[u8]) -> (quire_model::Document, Image) {
    let doc = quire_formats::open(bytes, "p.docx").unwrap();
    let Block::Para(p) = &doc.body[0] else { panic!("expected a paragraph") };
    let Inline::Image(img) = &p.objects[0] else { panic!("expected a picture") };
    let img = img.clone();
    (doc, img)
}

#[test]
fn a_pictures_line_is_read() {
    let line = r#"<a:ln w="76200"><a:solidFill><a:srgbClr val="FF0000"/></a:solidFill><a:prstDash val="dash"/></a:ln>"#;
    let (_, img) = image(&picture(line));
    let o = img.adjust.outline.expect("an outline");
    assert_eq!((o.color, o.width, o.dash), (0xFF0000FF, 6.0, LineDash::Dash));

    for none in ["", r#"<a:ln w="76200"/>"#, r#"<a:ln w="76200"><a:noFill/></a:ln>"#] {
        assert_eq!(image(&picture(none)).1.adjust.outline, None, "{none}");
    }
}

#[test]
fn a_new_pictures_line_is_saved() {
    let line = r#"<a:ln w="28575"><a:solidFill><a:srgbClr val="FFD428"/></a:solidFill><a:prstDash val="dash"/></a:ln>"#;
    let (mut doc, img) = image(&picture(line));
    let Block::Para(p) = &mut doc.body[0] else { unreachable!() };
    let Inline::Image(i) = &mut std::sync::Arc::make_mut(p).objects[0] else { unreachable!() };
    i.source_xml = None;
    let saved = quire_formats::docx::write(&doc).unwrap();
    assert_eq!(image(&saved).1.adjust.outline, img.adjust.outline);
}
