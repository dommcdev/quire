use quire_model::{Inline, Story};
use std::io::{Cursor, Write};

#[test]
fn ole_print_preview_keeps_the_original_vml_image_on_save() {
    // Word 11/14/15, including in a table: a 72 pt object at x=72 prints
    // the EPRINT rectangle starting at x=108, not the VML one at x=72.
    let rectangle = |x: u32| {
        [
            1,
            88,
            0,
            0,
            99,
            99,
            0,
            0,
            2540,
            2540,
            0x464d4520,
            65536,
            144,
            4,
            1,
            0,
            0,
            0,
            1000,
            1000,
            254,
            254,
            37,
            12,
            0x80000004,
            43,
            24,
            x,
            0,
            x + 48,
            98,
            14,
            20,
            0,
            0,
            20,
        ]
        .into_iter()
        .flat_map(u32::to_le_bytes)
        .collect::<Vec<_>>()
    };
    let mut file = cfb::CompoundFile::create(Cursor::new(Vec::new())).unwrap();
    file.create_stream("/\u{3}EPRINT")
        .unwrap()
        .write_all(&rectangle(50))
        .unwrap();
    file.flush().unwrap();
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opts = zip::write::SimpleFileOptions::default();
    zip.start_file("word/embeddings/s.xls", opts).unwrap();
    zip.write_all(&file.into_inner().into_inner()).unwrap();
    zip.start_file("word/media/p.emf", opts).unwrap();
    zip.write_all(&rectangle(0)).unwrap();
    zip.start_file("word/_rels/document.xml.rels", opts)
        .unwrap();
    zip.write_all(br#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
        <Relationship Id="pic" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="media/p.emf"/>
        <Relationship Id="obj" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/oleObject" Target="embeddings/s.xls"/>
        </Relationships>"#).unwrap();
    zip.start_file("word/document.xml", opts).unwrap();
    zip.write_all(br#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"
        xmlns:v="urn:schemas-microsoft-com:vml" xmlns:o="urn:schemas-microsoft-com:office:office"
        xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><w:body><w:p><w:r>
        <w:object><v:shape id="s" style="width:72pt;height:72pt"><v:imagedata r:id="pic"/></v:shape>
        <o:OLEObject Type="Embed" ProgID="Excel.Sheet.8" ShapeID="s" r:id="obj"/></w:object>
        </w:r></w:p></w:body></w:document>"#).unwrap();
    let bytes = zip.finish().unwrap().into_inner();
    let doc = quire_formats::open(&bytes, "a.docx").unwrap();
    let saved = quire_formats::save(&doc, quire_formats::SaveFormat::Docx).unwrap();
    for doc in [doc, quire_formats::open(&saved, "a.docx").unwrap()] {
        let p = doc.para(Story::Body, &[0]).unwrap();
        let Inline::Image(img) = &p.objects[0] else {
            panic!("expected an image")
        };
        assert_eq!(doc.media(&img.media).unwrap().data.bytes(), rectangle(50));
        assert_eq!(doc.media("p.emf").unwrap().data.bytes(), rectangle(0));
    }
}
