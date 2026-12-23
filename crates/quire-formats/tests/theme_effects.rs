//! Shapes without effects of their own have those of the theme's style that `a:effectRef` names.
//! Measured in Word.
use quire_model::{Block, Inline, ShapeEffects};
use std::io::{Cursor, Write};

/// The effects of a shape with `own` in its properties and `style` as its style.
fn effects(own: &str, style: &str) -> ShapeEffects {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let document = format!(r#"<w:document><w:body><w:p><w:r><w:drawing><wp:inline>
        <wp:extent cx="1270000" cy="1270000"/><a:graphic><a:graphicData><wps:wsp>
        <wps:spPr><a:prstGeom prst="rect"/>{own}</wps:spPr><wps:style>{style}</wps:style>
        </wps:wsp></a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p></w:body></w:document>"#);
    for (name, xml) in [
        ("[Content_Types].xml", r#"<Types><Default Extension="xml" ContentType="application/xml"/></Types>"#),
        ("word/_rels/document.xml.rels", r#"<Relationships><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/theme" Target="theme/theme1.xml"/></Relationships>"#),
        ("word/theme/theme1.xml", r#"<a:theme><a:themeElements><a:fmtScheme><a:effectStyleLst>
            <a:effectStyle><a:effectLst><a:outerShdw dist="127000" dir="0"><a:srgbClr val="FF0000"/></a:outerShdw></a:effectLst></a:effectStyle>
            <a:effectStyle><a:effectLst/></a:effectStyle>
            <a:effectStyle><a:effectLst><a:glow rad="127000"><a:schemeClr val="phClr"/></a:glow></a:effectLst></a:effectStyle>
            </a:effectStyleLst></a:fmtScheme></a:themeElements></a:theme>"#),
        ("word/document.xml", &document),
    ] {
        zip.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(xml.as_bytes()).unwrap();
    }
    let doc = quire_formats::open(&zip.finish().unwrap().into_inner(), "a.docx").unwrap();
    let Block::Para(p) = &doc.body[0] else { panic!() };
    let Inline::Shape(shape) = &p.objects[0] else { panic!() };
    shape.parts[0].effects.clone()
}

fn numbered(i: u32) -> String {
    format!(r#"<a:effectRef idx="{i}"><a:srgbClr val="00B050"/></a:effectRef>"#)
}

#[test]
fn a_style_number_names_the_themes_effects() {
    let first = effects("", &numbered(1)).shadow.unwrap();
    assert_eq!((first.dx, first.dy, first.color), (10.0, 0.0, 0xFF0000FF));
    for none in [0, 2] {
        let e = effects("", &numbered(none));
        assert!(e.shadow.is_none() && e.glow.is_none());
    }
    // Past the last one too; in the colour the shape gives, or black.
    assert_eq!(effects("", &numbered(3)).glow, Some((10.0, 0x00B050FF)));
    assert_eq!(effects("", &numbered(9)).glow, Some((10.0, 0x00B050FF)));
    assert_eq!(effects("", r#"<a:effectRef idx="3"/>"#).glow, Some((10.0, 0x000000FF)));
}

#[test]
fn a_shapes_own_effects_replace_them() {
    assert!(effects("<a:effectLst/>", &numbered(1)).shadow.is_none());
    let own = r#"<a:effectLst><a:outerShdw dist="12700" dir="0"><a:srgbClr val="0000FF"/></a:outerShdw></a:effectLst>"#;
    assert_eq!(effects(own, &numbered(1)).shadow.unwrap().color, 0x0000FFFF);
}
