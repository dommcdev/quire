//! A shape's outline has the width and shade of the theme's line style that `a:lnRef` names where
//! it has none itself; shades and tints mix in linear RGB. Measured in Word with Office 2007's theme.
use quire_model::{Block, Inline};
use std::io::{Cursor, Write};

/// The colour and width of a line with `own` in its properties and the theme's line style `idx`.
fn line(idx: u32, own: &str) -> (u32, f32) {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let document = format!(r#"<w:document><w:body><w:p><w:r><w:drawing><wp:inline>
        <wp:extent cx="1270000" cy="0"/><a:graphic><a:graphicData><wps:wsp>
        <wps:spPr><a:prstGeom prst="line"/>{own}</wps:spPr>
        <wps:style><a:lnRef idx="{idx}"><a:srgbClr val="4F81BD"/></a:lnRef></wps:style>
        </wps:wsp></a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p></w:body></w:document>"#);
    for (name, xml) in [
        ("[Content_Types].xml", r#"<Types><Default Extension="xml" ContentType="application/xml"/></Types>"#),
        ("word/_rels/document.xml.rels", r#"<Relationships><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/theme" Target="theme/theme1.xml"/></Relationships>"#),
        ("word/theme/theme1.xml", r#"<a:theme><a:themeElements><a:fmtScheme><a:lnStyleLst>
            <a:ln w="9525"><a:solidFill><a:schemeClr val="phClr"><a:shade val="95000"/><a:satMod val="105000"/></a:schemeClr></a:solidFill></a:ln>
            <a:ln w="25400"><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:ln>
            <a:ln w="38100"><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:ln>
            </a:lnStyleLst></a:fmtScheme></a:themeElements></a:theme>"#),
        ("word/document.xml", &document),
    ] {
        zip.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(xml.as_bytes()).unwrap();
    }
    let doc = quire_formats::open(&zip.finish().unwrap().into_inner(), "a.docx").unwrap();
    let Block::Para(p) = &doc.body[0] else { panic!() };
    let Inline::Shape(shape) = &p.objects[0] else { panic!() };
    (shape.parts[0].line.unwrap(), shape.parts[0].line_w)
}

fn own(w: &str, mods: &str) -> String {
    format!(r#"<a:ln {w}><a:solidFill><a:srgbClr val="4F81BD">{mods}</a:srgbClr></a:solidFill></a:ln>"#)
}

#[test]
fn a_style_number_names_the_themes_line() {
    assert_eq!(line(1, ""), (0x4A7EBBFF, 0.75));
    assert_eq!(line(2, ""), (0x4F81BDFF, 2.0));
    assert_eq!(line(3, "<a:ln/>"), (0x4F81BDFF, 3.0));
    // Past the last one it's that.
    assert_eq!(line(9, ""), (0x4F81BDFF, 3.0));
    assert_eq!(line(9, &own("", "")), (0x4F81BDFF, 3.0));
    assert_eq!(line(0, &own("", "")), (0x4F81BDFF, 0.75));
    assert_eq!(line(3, &own(r#"w="12700""#, "")), (0x4F81BDFF, 1.0));
}

#[test]
fn shades_and_tints_are_linear() {
    assert_eq!(line(1, &own("", r#"<a:shade val="50000"/>"#)).0, 0x385D8AFF);
    assert_eq!(line(1, &own("", r#"<a:tint val="50000"/>"#)).0, 0xC2CDE1FF);
}
