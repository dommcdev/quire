use std::io::{Cursor, Write};

#[test]
fn vml_frame_background_uses_600_pixels_per_inch() {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opts = zip::write::SimpleFileOptions::default();
    for (name, xml) in [
        (
            "[Content_Types].xml",
            r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>"#,
        ),
        (
            "_rels/.rels",
            r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#,
        ),
        (
            "word/_rels/document.xml.rels",
            r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="media/tile.png"/></Relationships>"#,
        ),
        (
            "word/document.xml",
            r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:v="urn:schemas-microsoft-com:vml" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">
            <w:background w:color="FFFFFF"><v:background><v:fill type="frame" r:id="rId2"/></v:background></w:background>
            <w:body><w:p/></w:body></w:document>"#,
        ),
    ] {
        zip.start_file(name, opts).unwrap();
        zip.write_all(xml.as_bytes()).unwrap();
    }
    zip.start_file("word/media/tile.png", opts).unwrap();
    let mut png = Cursor::new(Vec::new());
    image::DynamicImage::new_rgb8(600, 300)
        .write_to(&mut png, image::ImageFormat::Png)
        .unwrap();
    zip.write_all(&png.into_inner()).unwrap();
    let doc = quire_formats::open(&zip.finish().unwrap().into_inner(), "frame.docx").unwrap();
    // Word's PDF uses a 200 x 100 pattern with a 0.36 pt transform.
    assert_eq!(
        doc.settings.background_tile,
        Some(("tile.png".into(), 72.0, 36.0))
    );
}
