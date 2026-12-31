//! Text boxes of styled shapes: the colour of their automatic text and the room their outline
//! takes, and pictures that name no part (measured in Word).
use quire_model::{Block, Inline, Rgb};
use std::io::{Cursor, Write};

fn open(graphic: &str) -> quire_model::Document {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let document = format!(
        r#"<w:document><w:body><w:p><w:r><w:drawing><wp:inline><wp:extent cx="1270000" cy="635000"/>
        <a:graphic><a:graphicData>{graphic}</a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p></w:body></w:document>"#
    );
    for (name, xml) in [("[Content_Types].xml", r#"<Types><Default Extension="xml" ContentType="application/xml"/></Types>"#), ("word/document.xml", &document)] {
        zip.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(xml.as_bytes()).unwrap();
    }
    quire_formats::open(&zip.finish().unwrap().into_inner(), "a.docx").unwrap()
}

/// The left inset and the colour of automatic text of a shape with outline `ln`.
fn shape(ln: &str) -> (f32, Option<Rgb>) {
    let d = open(&format!(
        r#"<wps:wsp><wps:spPr><a:prstGeom prst="rect"/><a:solidFill><a:srgbClr val="FFC000"/></a:solidFill>{ln}</wps:spPr>
        <wps:style><a:lnRef idx="2"><a:srgbClr val="0000FF"/></a:lnRef><a:fontRef idx="minor"><a:srgbClr val="FF0000"/></a:fontRef></wps:style>
        <wps:txbx><w:txbxContent><w:p><w:r><w:t>Text</w:t></w:r></w:p></w:txbxContent></wps:txbx>
        <wps:bodyPr lIns="0" tIns="0" rIns="0" bIns="0"/></wps:wsp>"#
    ));
    let Block::Para(p) = &d.body[0] else { panic!() };
    let Inline::Shape(s) = &p.objects[0] else { panic!() };
    (s.parts[0].text_room()[0], s.parts[0].effects.ink)
}

#[test]
fn automatic_text_has_the_styles_font_colour() {
    assert_eq!(shape("").1, Some(Rgb(0xFF0000)));
}

#[test]
fn text_keeps_clear_of_an_outline_that_isnt_drawn() {
    // Without a theme the second line style is 1.5pt wide.
    assert_eq!(shape("<a:ln><a:noFill/></a:ln>").0, 0.75);
    assert_eq!(shape(r#"<a:ln w="50800"><a:noFill/></a:ln>"#).0, 2.0);
}

#[test]
fn a_picture_that_names_no_part_keeps_its_room() {
    let d = open(r#"<pic:pic><pic:blipFill><a:blip cstate="print"/></pic:blipFill><pic:spPr/></pic:pic>"#);
    let Block::Para(p) = &d.body[0] else { panic!() };
    assert!(matches!(&p.objects[0], Inline::Image(i) if i.media.is_empty() && i.cx == 1_270_000));
}
