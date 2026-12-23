//! `a:custDash`: lengths in line widths, as thousandths of a percent or with a percent sign; an empty
//! list is a solid line (measured in Word).

use std::io::{Cursor, Write};

use quire_model::*;

fn dashes(list: &str) -> Option<Vec<f32>> {
    let document = format!(
        r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:wps="http://schemas.microsoft.com/office/word/2010/wordprocessingShape"><w:body><w:p><w:r><w:drawing><wp:inline><wp:extent cx="2540000" cy="1524000"/><a:graphic><a:graphicData uri="http://schemas.microsoft.com/office/word/2010/wordprocessingShape"><wps:wsp><wps:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="2540000" cy="1524000"/></a:xfrm><a:prstGeom prst="rect"/><a:ln w="12700"><a:solidFill><a:srgbClr val="FF0000"/></a:solidFill><a:custDash>{list}</a:custDash></a:ln></wps:spPr><wps:bodyPr/></wps:wsp></a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p></w:body></w:document>"#
    );
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opts = zip::write::SimpleFileOptions::default();
    for (name, data) in [
        ("[Content_Types].xml", r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>"#),
        ("_rels/.rels", r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#),
        ("word/document.xml", &document),
    ] {
        zip.start_file(name, opts).unwrap();
        zip.write_all(data.as_bytes()).unwrap();
    }
    let doc = quire_formats::open(&zip.finish().unwrap().into_inner(), "dash.docx").unwrap();
    let Block::Para(p) = &doc.body[0] else { panic!("a paragraph") };
    let Some(Inline::Shape(d)) = p.objects.first() else { panic!("a shape") };
    d.parts[0].effects.dashes.as_deref().map(<[f32]>::to_vec)
}

#[test]
fn custom_dashes_are_read_in_line_widths() {
    assert_eq!(dashes(r#"<a:ds d="800000" sp="300000"/><a:ds d="105000" sp="35000"/>"#), Some(vec![8.0, 3.0, 1.05, 0.35]));
    assert_eq!(dashes(r#"<a:ds d="800%" sp="300%"/>"#), Some(vec![8.0, 3.0]));
    assert_eq!(dashes(""), None);
}
