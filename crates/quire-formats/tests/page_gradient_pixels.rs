use std::io::{Cursor, Write};

#[test]
fn radial_tiles_sample_from_the_leading_pixel_edge() {
    // Measured in Word's PDF image streams for corner and centre focus.
    for (focus, size) in [("0,0", (81, 61)), (".5,.5", (164, 123))] {
        let xml = format!(r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"
            xmlns:v="urn:schemas-microsoft-com:vml" xmlns:o="urn:schemas-microsoft-com:office:office">
            <w:background w:color="000000"><v:background><v:fill colors="0 black;1 white" focus="100%"
            focusposition="{focus}" type="gradientRadial" method="none"><o:fill type="gradientCenter"/>
            </v:fill></v:background></w:background><w:body><w:p/></w:body></w:document>"#);
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        zip.start_file("word/document.xml", zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(xml.as_bytes()).unwrap();
        zip.start_file("word/_rels/document.xml.rels", zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(br#"<Relationships><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/settings" Target="settings.xml"/></Relationships>"#).unwrap();
        zip.start_file("word/settings.xml", zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(b"<w:settings><w:displayBackgroundShape/></w:settings>").unwrap();
        let doc = quire_formats::open(&zip.finish().unwrap().into_inner(), "radial.docx").unwrap();
        let (name, _, _) = doc.settings.background_tile.as_ref().unwrap();
        let img = image::load_from_memory(&doc.media(name).unwrap().data).unwrap().to_rgb8();
        assert_eq!(img.dimensions(), size);
        if focus == "0,0" {
            assert_eq!(img.get_pixel(0, 0).0, [0; 3]);
            assert_eq!(img.get_pixel(0, 60).0, [251; 3]);
        }
    }
}
