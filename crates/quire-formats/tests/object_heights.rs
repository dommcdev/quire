//! The height of floating objects in the stack, and VML text boxes that don't wrap.
use std::io::{Cursor, Write};

use quire_model::{Anchor, Geom, Inline, Story};

fn drawing(xml: &str) -> quire_model::Document {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    zip.start_file("word/document.xml", zip::write::SimpleFileOptions::default()).unwrap();
    write!(zip, r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:v="urn:schemas-microsoft-com:vml" xmlns:o="urn:schemas-microsoft-com:office:office" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:wps="http://schemas.microsoft.com/office/word/2010/wordprocessingShape"><w:body><w:p><w:r>{xml}</w:r></w:p></w:body></w:document>"#).unwrap();
    quire_formats::open(&zip.finish().unwrap().into_inner(), "a.docx").unwrap()
}

fn shape(doc: &quire_model::Document) -> &quire_model::Drawing {
    match &doc.para(Story::Body, &[0]).unwrap().objects[0] {
        Inline::Shape(d) => d,
        o => panic!("{o:?}"),
    }
}

#[test]
fn heights_are_read() {
    let vml = |z: &str| shape(&drawing(&format!(r#"<w:pict><v:rect style="position:absolute;width:60pt;height:40pt;{z}"/></w:pict>"#))).anchor.clone().unwrap();
    assert_eq!(vml("z-index:900").height, Anchor::vml_height(900));
    assert_eq!(vml("").height, Anchor::vml_height(0));
    assert!(vml("z-index:-900").behind && vml("z-index:-900").height == Anchor::vml_height(-900));
    let doc = drawing(r#"<w:drawing><wp:anchor relativeHeight="900" behindDoc="0"><wp:positionH relativeFrom="page"><wp:posOffset>0</wp:posOffset></wp:positionH><wp:positionV relativeFrom="page"><wp:posOffset>0</wp:posOffset></wp:positionV><wp:extent cx="762000" cy="508000"/><wp:wrapNone/><wp:docPr id="1" name="s"/><a:graphic><a:graphicData uri="http://schemas.microsoft.com/office/word/2010/wordprocessingShape"><wps:wsp><wps:cNvSpPr/><wps:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="762000" cy="508000"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></wps:spPr><wps:bodyPr/></wps:wsp></a:graphicData></a:graphic></wp:anchor></w:drawing>"#);
    let a = shape(&doc).anchor.as_ref().unwrap();
    assert_eq!((a.height, a.relative_height()), (Anchor::drawing_height(900), 900));
}

#[test]
fn a_vml_text_box_that_does_not_wrap() {
    let doc = drawing(r##"<w:pict><v:shapetype id="_x0000_t202" coordsize="21600,21600" o:spt="202" path="m,l,21600r21600,l21600,xe"/><v:shape type="#_x0000_t202" style="position:absolute;width:447pt;height:123pt;mso-wrap-style:none"><v:textbox><w:txbxContent><w:p><w:r><w:t>text</w:t></w:r></w:p></w:txbxContent></v:textbox></v:shape></w:pict>"##);
    let part = &shape(&doc).parts[0];
    assert!(part.no_wrap && matches!(&part.geom, Geom::Preset(n, _) if **n == *"rect"));
}

#[test]
fn moving_a_shape_keeps_its_height_distances_and_lock() {
    let anchor = r#"distT="1" distB="2" distL="114300" distR="4" simplePos="0" relativeHeight="900" behindDoc="0" locked="1" layoutInCell="1" allowOverlap="0""#;
    let doc = drawing(&format!(r#"<w:drawing><wp:anchor {anchor}><wp:simplePos x="0" y="0"/><wp:positionH relativeFrom="page"><wp:posOffset>0</wp:posOffset></wp:positionH><wp:positionV relativeFrom="page"><wp:posOffset>0</wp:posOffset></wp:positionV><wp:extent cx="762000" cy="508000"/><wp:wrapSquare wrapText="bothSides"/><wp:docPr id="1" name="s"/><a:graphic><a:graphicData uri="http://schemas.microsoft.com/office/word/2010/wordprocessingShape"><wps:wsp><wps:cNvSpPr/><wps:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="762000" cy="508000"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></wps:spPr><wps:bodyPr/></wps:wsp></a:graphicData></a:graphic></wp:anchor></w:drawing>"#));
    let mut d = shape(&doc).clone();
    d.anchor.as_mut().unwrap().x = 635;
    quire_formats::docx::patch_shape_geometry(&mut d, None);
    assert!(d.source_xml.contains("<wp:posOffset>635</wp:posOffset>"));
    for attr in anchor.split(' ') {
        assert!(d.source_xml.contains(attr), "{attr} is missing from {}", d.source_xml);
    }
}
