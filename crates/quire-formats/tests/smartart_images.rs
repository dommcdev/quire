use quire_model::{Inline, Story};
use std::io::{Cursor, Write};

#[test]
fn smartart_picture_fills_use_the_drawing_relationships() {
    let r = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let mut add = |name: &str, xml: &str| {
        zip.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(xml.as_bytes()).unwrap();
    };
    add(
        "word/document.xml",
        r#"<w:document><w:body><w:p><w:r><w:drawing>
        <wp:inline><wp:extent cx="40000" cy="10000"/>
        <a:graphic><a:graphicData><dgm:relIds/></a:graphicData></a:graphic>
        </wp:inline></w:drawing></w:r></w:p></w:body></w:document>"#,
    );
    add(
        "word/_rels/document.xml.rels",
        r#"<Relationships>
        <Relationship Id="rId1" Type="http://schemas.microsoft.com/office/2007/relationships/diagramDrawing" Target="diagrams/drawing1.xml"/>
        </Relationships>"#,
    );
    let mut rels = String::new();
    let mut shapes = String::new();
    // Word shows four distinct pictures, even though rId1 also names the drawing.
    for i in 1..=4 {
        add(&format!("word/media/image{i}.png"), "image");
        rels.push_str(&format!(
            r#"<Relationship Id="rId{i}" Type="{r}/image" Target="../media/image{i}.png"/>"#
        ));
        shapes.push_str(&format!(
            r#"<dsp:sp><dsp:spPr>
            <a:xfrm><a:off x="{}" y="0"/><a:ext cx="10000" cy="10000"/></a:xfrm>
            <a:blipFill><a:blip r:embed="rId{i}"/></a:blipFill>
            </dsp:spPr></dsp:sp>"#,
            (i - 1) * 10000
        ));
    }
    add(
        "word/diagrams/_rels/drawing1.xml.rels",
        &format!("<Relationships>{rels}</Relationships>"),
    );
    add(
        "word/diagrams/drawing1.xml",
        &format!("<dsp:drawing><dsp:spTree>{shapes}</dsp:spTree></dsp:drawing>"),
    );
    let bytes = zip.finish().unwrap().into_inner();
    let doc = quire_formats::open(&bytes, "x.docx").unwrap();
    let p = doc.para(Story::Body, &[0]).unwrap();
    let Inline::Shape(shape) = &p.objects[0] else {
        panic!("missing diagram")
    };
    let images: Vec<_> = shape
        .parts
        .iter()
        .filter_map(|p| p.image.as_deref())
        .collect();
    assert_eq!(
        images,
        ["image1.png", "image2.png", "image3.png", "image4.png"]
    );
}
