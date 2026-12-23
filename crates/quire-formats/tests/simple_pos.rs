use quire_model::*;
use std::io::{Cursor, Read as _, Write as _};

/// The anchor of a shape with `simplePos=on`, `wp:simplePos` attributes `at` and, from the
/// margin, the horizontal position `h`.
fn anchor(on: &str, at: &str, h: &str) -> Anchor {
    let body = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:wps="http://schemas.microsoft.com/office/word/2010/wordprocessingShape"><w:body><w:p><w:r><w:drawing><wp:anchor distT="0" distB="0" distL="0" distR="0" simplePos="{on}" relativeHeight="1" behindDoc="0" locked="0" layoutInCell="1" allowOverlap="1"><wp:simplePos {at}/><wp:positionH relativeFrom="margin">{h}</wp:positionH><wp:positionV relativeFrom="paragraph"><wp:posOffset>5</wp:posOffset></wp:positionV><wp:extent cx="409575" cy="409575"/><wp:wrapNone/><wp:docPr id="1" name="Picture 1"/><a:graphic><a:graphicData uri="http://schemas.microsoft.com/office/word/2010/wordprocessingShape"><wps:wsp><wps:cNvSpPr/><wps:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="409575" cy="409575"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:solidFill><a:srgbClr val="FF0000"/></a:solidFill></wps:spPr><wps:bodyPr/></wps:wsp></a:graphicData></a:graphic></wp:anchor></w:drawing></w:r></w:p><w:sectPr/></w:body></w:document>"#
    );
    let saved = quire_formats::save(&Document::default(), quire_formats::SaveFormat::Docx).unwrap();
    let mut zin = zip::ZipArchive::new(Cursor::new(saved)).unwrap();
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for i in 0..zin.len() {
        let mut f = zin.by_index(i).unwrap();
        let name = f.name().to_owned();
        let mut data = Vec::new();
        f.read_to_end(&mut data).unwrap();
        if name == "word/document.xml" {
            data = body.clone().into_bytes();
        }
        out.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
        out.write_all(&data).unwrap();
    }
    let doc = quire_formats::open(&out.finish().unwrap().into_inner(), "a.docx").unwrap();
    let p = doc.para(Story::Body, &[0]).unwrap();
    let Some(Inline::Shape(d)) = p.objects.first() else { panic!("a shape") };
    d.anchor.clone().unwrap()
}

#[test]
fn a_simple_position_counts_from_the_page() {
    let off = "<wp:posOffset>7</wp:posOffset>";
    // Word reads EMUs and measures with a unit alike.
    for at in [r#"x="3600000" y="1800000""#, r#"x="10cm" y="5cm""#] {
        for on in ["1", "true"] {
            let a = anchor(on, at, off);
            assert_eq!((a.rel_x, a.rel_y), (AnchorRel::Page, AnchorRel::Page));
            assert!((a.x - 3_600_000).abs() < 700 && (a.y - 1_800_000).abs() < 700, "{}, {}", a.x, a.y);
            assert!(!a.layout_in_cell);
        }
        let a = anchor("0", at, off);
        assert_eq!((a.rel_x, a.x, a.rel_y, a.y), (AnchorRel::Margin, 7, AnchorRel::Paragraph, 5));
        assert!(a.layout_in_cell);
    }
    // An alignment wins over it, on its own axis.
    let a = anchor("1", r#"x="3600000" y="1800000""#, "<wp:align>right</wp:align>");
    assert_eq!((a.rel_x, a.align_x, a.rel_y, a.y), (AnchorRel::Margin, Some(PosAlign::End), AnchorRel::Page, 1_800_000));
}
