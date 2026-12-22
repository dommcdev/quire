use quire_model::{Block, Inline};
use std::io::{Cursor, Write};

fn open_pic_docx(outer_shdw: &str) -> quire_model::Image {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let doc_xml = format!(
        r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"
            xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"
            xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing"
            xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"
            xmlns:pic="http://schemas.openxmlformats.org/drawingml/2006/picture">
          <w:body><w:p><w:r><w:drawing><wp:inline>
            <wp:extent cx="914400" cy="457200"/>
            <wp:docPr id="1" name="Pic 1"/>
            <a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture">
              <pic:pic>
                <pic:nvPicPr><pic:cNvPr id="0" name="p.png"/><pic:cNvPicPr/></pic:nvPicPr>
                <pic:blipFill><a:blip r:embed="rId1"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill>
                <pic:spPr>
                  <a:xfrm><a:off x="0" y="0"/><a:ext cx="914400" cy="457200"/></a:xfrm>
                  <a:prstGeom prst="rect"/>
                  <a:effectLst>{outer_shdw}</a:effectLst>
                </pic:spPr>
              </pic:pic>
            </a:graphicData></a:graphic>
          </wp:inline></w:drawing></w:r></w:p></w:body></w:document>"#
    );
    for (name, data) in [
        ("[Content_Types].xml", br#"<Types><Default Extension="xml" ContentType="application/xml"/><Default Extension="png" ContentType="image/png"/></Types>"#.as_slice()),
        ("word/_rels/document.xml.rels", br#"<Relationships><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="media/image1.png"/></Relationships>"#),
        ("word/document.xml", doc_xml.as_bytes()),
        ("word/media/image1.png", b""),
    ] {
        zip.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(data).unwrap();
    }
    let doc = quire_formats::open(&zip.finish().unwrap().into_inner(), "shadow.docx").unwrap();
    let Block::Para(p) = &doc.body[0] else { panic!("expected para") };
    let Inline::Image(img) = &p.objects[0] else { panic!("expected image") };
    img.clone()
}

#[test]
fn picture_outer_shadow_parses_scale_alignment_offset_blur_and_alpha() {
    // Word: omitted dist defaults to 0; sx=200000 sy=200000 algn=tl scales 2x from top-left.
    let img = open_pic_docx(r#"<a:outerShdw sx="200000" sy="200000" algn="tl" rotWithShape="0"><a:prstClr val="black"/></a:outerShdw>"#);
    let sh = img.adjust.shadow.expect("picture shadow");
    assert_eq!(sh.dx, 0.0);
    assert_eq!(sh.dy, 0.0);
    assert_eq!(sh.color, 0x0000_00FF);
    let (x, y, w, h) = sh.rect(72.0, 72.0, 72.0, 36.0);
    assert!((x - 72.0).abs() < 0.01 && (y - 72.0).abs() < 0.01);
    assert!((w - 144.0).abs() < 0.01 && (h - 72.0).abs() < 0.01);

    // Word: dist=107763 EMU at dir=2700000 (45 deg) shifts (+6, +6) pt, blurRad=50800 is 4 pt, alpha=50000 is 50%.
    let img2 = open_pic_docx(r#"<a:outerShdw blurRad="50800" dist="107763" dir="2700000" algn="ctr" rotWithShape="0"><a:srgbClr val="808080"><a:alpha val="50000"/></a:srgbClr></a:outerShdw>"#);
    let sh2 = img2.adjust.shadow.expect("blurred shadow");
    assert!((sh2.dx - 6.0).abs() < 0.05 && (sh2.dy - 6.0).abs() < 0.05);
    assert!((sh2.blur - 4.0).abs() < 0.01);
    assert_eq!(sh2.color >> 8, 0x808080);
    assert!(((sh2.color & 0xFF) as i32 - 128).abs() <= 1, "alpha {:02x}", sh2.color & 0xFF);
    let (x2, y2, w2, h2) = sh2.rect(72.0, 72.0, 72.0, 36.0);
    assert!((x2 - 78.0).abs() < 0.05 && (y2 - 78.0).abs() < 0.05);
    assert!((w2 - 72.0).abs() < 0.01 && (h2 - 36.0).abs() < 0.01);
}
