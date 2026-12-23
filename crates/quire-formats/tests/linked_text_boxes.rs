//! The names linked text boxes go by.
use quire_model::{Inline, Story};
use std::io::{Cursor, Write};

/// Each shape part's name and the next one's.
fn links(body: &str) -> Vec<(String, String)> {
    let document = format!(
        r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:v="urn:schemas-microsoft-com:vml"
        xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"
        xmlns:wps="http://schemas.microsoft.com/office/word/2010/wordprocessingShape"><w:body><w:p>{body}</w:p></w:body></w:document>"#
    );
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
        ("word/document.xml", &document),
    ] {
        zip.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(xml.as_bytes()).unwrap();
    }
    let doc = quire_formats::open(&zip.finish().unwrap().into_inner(), "linked.docx").unwrap();
    let p = doc.para(Story::Body, &[0]).unwrap();
    let shapes = p.objects.iter().filter_map(|o| if let Inline::Shape(d) = o { Some(&d.parts[0]) } else { None });
    shapes.map(|p| p.effects.link.as_ref().map_or(Default::default(), |l| (l.id.to_string(), l.next.to_string()))).collect()
}

#[test]
fn drawingml_boxes_go_by_chain_and_place() {
    let shape = |text: &str| {
        format!(
            r#"<w:r><w:drawing><wp:inline><wp:extent cx="762000" cy="381000"/><wp:docPr id="1" name="a"/><a:graphic><a:graphicData uri="http://schemas.microsoft.com/office/word/2010/wordprocessingShape"><wps:wsp><wps:cNvSpPr txBox="1"/><wps:spPr>
            <a:xfrm><a:off x="0" y="0"/><a:ext cx="762000" cy="381000"/></a:xfrm><a:prstGeom prst="rect"/></wps:spPr>{text}<wps:bodyPr/></wps:wsp></a:graphicData></a:graphic></wp:inline></w:drawing></w:r>"#
        )
    };
    let text = "<w:txbxContent><w:p><w:r><w:t>x</w:t></w:r></w:p></w:txbxContent>";
    let all = [format!(r#"<wps:txbx id="3">{text}</wps:txbx>"#), r#"<wps:linkedTxbx id="3" seq="1"/>"#.into(), format!("<wps:txbx>{text}</wps:txbx>")];
    let got = links(&all.map(|t| shape(&t)).concat());
    let name = |a: &str, b: &str| (a.to_string(), b.to_string());
    assert_eq!(got, [name("3/0", "3/1"), name("3/1", "3/2"), name("", "")]);
}

#[test]
fn vml_boxes_go_by_the_shapes_id() {
    let got = links(
        r##"<w:r><w:pict><v:rect id="one" style="width:60pt;height:30pt"><v:textbox style="mso-next-textbox:#two"><w:txbxContent><w:p/></w:txbxContent></v:textbox></v:rect></w:pict></w:r>"##,
    );
    assert_eq!(got, [("one".to_string(), "two".to_string())]);
}
