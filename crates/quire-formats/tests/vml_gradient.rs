use quire_model::{Inline, Story};
use std::io::{Cursor, Write};

#[test]
fn vml_diagonal_gradient_scales_to_rectangle() {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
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
            "word/document.xml",
            r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:v="urn:schemas-microsoft-com:vml">
          <w:body><w:p><w:r><w:pict>
            <v:rect style="width:144pt;height:72pt" fillcolor="black">
              <v:fill type="gradient" angle="-45" color2="white"/>
            </v:rect>
          </w:pict></w:r></w:p></w:body></w:document>"#,
        ),
    ] {
        zip.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(xml.as_bytes()).unwrap();
    }
    let bytes = zip.finish().unwrap().into_inner();
    let doc = quire_formats::open(&bytes, "gradient.docx").unwrap();
    let p = doc.para(Story::Body, &[0]).unwrap();
    let Inline::Shape(shape) = &p.objects[0] else {
        panic!()
    };
    let gradient = shape.parts[0].effects.gradient.as_ref().unwrap();
    // Word: dark upper right, light lower left, equal grays across the other diagonal.
    assert!((gradient.angle - 116.565).abs() < 0.01);
    assert_eq!(gradient.stops, [(0.0, 0x000000ff), (1.0, 0xffffffff)]);
}
