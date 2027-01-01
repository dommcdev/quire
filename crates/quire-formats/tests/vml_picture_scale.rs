use quire_model::{Document, Editor, Image, Inline, Pos};
use std::io::{Cursor, Write};

const SHAPE: &str = r#"<v:shape o:spt="75" style="width:379.5pt;height:244.5pt"><v:imagedata r:id="rId1"/></v:shape>"#;

fn images(doc: &Document) -> Vec<Image> {
    let p = doc.body[0].as_para().unwrap();
    p.objects.iter().map(|o| if let Inline::Image(i) = o { i.clone() } else { panic!() }).collect()
}

#[test]
fn in_line_vml_pictures_have_a_scale_in_thousandths() {
    // Word's PDFs: a picture of 120 × 106 pixels at 96 dpi, and an object of 7500 × 4980 twips.
    let body = format!(r#"<w:r><w:pict>{SHAPE}</w:pict></w:r><w:r><w:object w:dxaOrig="7500" w:dyaOrig="4980"><v:shape o:spt="75" style="width:134pt;height:105pt"><v:imagedata r:id="rId1"/></v:shape></w:object></w:r>"#);
    let mut png = Vec::from(*b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\0\x78\0\0\0\x6a\x08\x02\0\0\0");
    png.extend(0xf8180215_u32.to_be_bytes());
    png.extend(b"\0\0\0\0IDAT\x35\xaf\x06\x1e\0\0\0\0IEND\xae\x42\x60\x82");
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let rels = br#"<Relationships><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="media/a.png"/></Relationships>"#;
    let document = format!("<w:document><w:body><w:p>{body}</w:p></w:body></w:document>");
    for (name, data) in [("word/document.xml", document.as_bytes()), ("word/_rels/document.xml.rels", rels), ("word/media/a.png", &png)] {
        zip.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(data).unwrap();
    }
    let doc = quire_formats::open(&zip.finish().unwrap().into_inner(), "scale.docx").unwrap();
    let sizes: Vec<_> = images(&doc).iter().map(|i| (i.cx, i.cy)).collect();
    // 1800 × 4.217, 1590 × 3.075; 7500 × 0.357, 4980 × 0.422 twips.
    assert_eq!(sizes, [(4_820_031, 3_104_674), (1_700_213, 1_334_491)]);

    // The stored size stays as it is until the picture is resized.
    let mut e = Editor::new(doc);
    let at = Pos::body(&[0], 3);
    e.update_image(&at, |i| i.set_size(1_270_000, 635_000));
    let saved = quire_formats::open(&quire_formats::save(&e.doc, quire_formats::SaveFormat::Docx).unwrap(), "saved.docx").unwrap();
    let saved = images(&saved);
    assert!(saved[0].source_xml.as_ref().unwrap().contains("width:379.5pt;height:244.5pt"));
    assert!(saved[1].source_xml.as_ref().unwrap().contains("width:100.00pt;height:50.00pt"), "{:?}", saved[1].source_xml);
}
