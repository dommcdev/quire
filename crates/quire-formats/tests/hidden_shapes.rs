use quire_model::{Block, Inline};
use std::io::{Cursor, Write};

#[test]
fn hidden_shapes_preserve_xml_without_visible_objects() {
    let xml = r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"
        xmlns:v="urn:schemas-microsoft-com:vml"
        xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing"
        xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006"
        xmlns:wps="http://schemas.microsoft.com/office/word/2010/wordprocessingShape">
        <w:body><w:p><w:r>
        <w:pict><v:shape style="position:absolute;width:50pt;height:50pt;visibility:hidden"/></w:pict>
        <mc:AlternateContent><mc:Choice Requires="wps"><w:drawing><wp:anchor>
        <wp:extent cx="1066800" cy="1209675"/><wp:docPr id="1" name="Box" hidden="1"/>
        </wp:anchor></w:drawing></mc:Choice><mc:Fallback>
        <w:pict><v:rect style="width:84pt;height:95.25pt"/></w:pict>
        </mc:Fallback></mc:AlternateContent>
        <w:pict><v:rect style="width:50pt;height:50pt;visibility:visible"/></w:pict>
        </w:r></w:p></w:body></w:document>"#;
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    zip.start_file(
        "word/document.xml",
        zip::write::SimpleFileOptions::default(),
    )
    .unwrap();
    zip.write_all(xml.as_bytes()).unwrap();
    let doc = quire_formats::docx::read(&zip.finish().unwrap().into_inner()).unwrap();
    let Block::Para(p) = &doc.body[0] else {
        panic!()
    };
    assert!(matches!(&p.objects[0], Inline::Opaque(s) if s.contains("visibility:hidden")));
    assert!(matches!(&p.objects[1], Inline::Opaque(s) if s.contains("mc:Fallback")));
    assert!(matches!(&p.objects[2], Inline::Shape(_)));
}
