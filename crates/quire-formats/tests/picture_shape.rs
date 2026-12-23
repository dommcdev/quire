//! A picture's shape (`pic:spPr` geometry) is read, and written for a picture without its source.

use std::io::{Cursor, Write};

use quire_model::{Block, Geom, Image, Inline, PictureShape};

fn picture(geometry: &str) -> Vec<u8> {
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
              <pic:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="762000" cy="508000"/></a:xfrm>{geometry}</pic:spPr>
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
fn a_pictures_shape_is_read_and_saved() {
    let round = r#"<a:prstGeom prst="roundRect"><a:avLst><a:gd name="adj" fmla="val 40000"/></a:avLst></a:prstGeom>"#;
    let (mut doc, img) = image(&picture(round));
    let shape = img.adjust.shape;
    assert_eq!(shape, PictureShape::new(Geom::Preset("roundRect".into(), vec![("adj".into(), 40_000)])));

    let Block::Para(p) = &mut doc.body[0] else { unreachable!() };
    let Inline::Image(i) = &mut std::sync::Arc::make_mut(p).objects[0] else { unreachable!() };
    i.source_xml = None;
    let saved = quire_formats::docx::write(&doc).unwrap();
    assert_eq!(image(&saved).1.adjust.shape, shape);

    for plain in [r#"<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>"#, ""] {
        assert_eq!(image(&picture(plain)).1.adjust.shape, None, "{plain}");
    }
}
