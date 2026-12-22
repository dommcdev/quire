use quire_model::{Block, Inline};
use std::io::{Cursor, Write};

#[test]
fn theme_gradient_resolves_placeholder_and_stop_modifiers() {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, xml) in [
        ("[Content_Types].xml", r#"<Types><Default Extension="xml" ContentType="application/xml"/></Types>"#),
        ("word/_rels/document.xml.rels", r#"<Relationships><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/theme" Target="theme/theme1.xml"/></Relationships>"#),
        ("word/theme/theme1.xml", r#"<a:theme><a:themeElements><a:fmtScheme><a:fillStyleLst>
            <a:solidFill><a:schemeClr val="phClr"/></a:solidFill>
            <a:gradFill><a:gsLst>
            <a:gs pos="0"><a:schemeClr val="phClr"><a:tint val="50000"/><a:satMod val="300000"/></a:schemeClr></a:gs>
            <a:gs pos="100000"><a:schemeClr val="phClr"><a:tint val="15000"/><a:satMod val="350000"/></a:schemeClr></a:gs>
            </a:gsLst><a:lin ang="16200000"/></a:gradFill>
            </a:fillStyleLst></a:fmtScheme></a:themeElements></a:theme>"#),
        ("word/document.xml", r#"<w:document><w:body><w:p><w:r><w:drawing><wp:inline>
            <wp:extent cx="1270000" cy="1270000"/><a:graphic><a:graphicData><wps:wsp>
            <wps:spPr><a:prstGeom prst="rect"/></wps:spPr>
            <wps:style><a:fillRef idx="2"><a:srgbClr val="4F81BD"/></a:fillRef></wps:style>
            </wps:wsp></a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p></w:body></w:document>"#),
    ] {
        zip.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(xml.as_bytes()).unwrap();
    }
    let doc = quire_formats::open(&zip.finish().unwrap().into_inner(), "gradient.docx").unwrap();
    let Block::Para(p) = &doc.body[0] else { panic!() };
    let Inline::Shape(shape) = &p.objects[0] else { panic!() };
    let gradient = shape.parts[0].effects.gradient.as_ref().unwrap();
    assert_eq!(gradient.angle, 270.0);
    // Word's rasterized bottom and top edges, allowing for sampling inside the outline.
    for ((_, color), expected) in gradient.stops.iter().zip([[164, 196, 255], [228, 237, 255]]) {
        for (actual, target) in color.to_be_bytes().into_iter().zip(expected) {
            assert!(actual.abs_diff(target) <= 4, "{color:08x}");
        }
    }
}
