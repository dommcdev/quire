//! VML shadows and gradient fills, and DrawingML shadows, as measured in Word.
use quire_model::{GradientBlend, Inline, ShapeEffects, Story};
use std::io::{Cursor, Write};

fn effects(drawing: &str) -> ShapeEffects {
    let document = format!(
        r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:v="urn:schemas-microsoft-com:vml"
        xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"
        xmlns:wps="http://schemas.microsoft.com/office/word/2010/wordprocessingShape"><w:body><w:p><w:r>{drawing}</w:r></w:p></w:body></w:document>"#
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
    let doc = quire_formats::open(&zip.finish().unwrap().into_inner(), "shadow.docx").unwrap();
    let p = doc.para(Story::Body, &[0]).unwrap();
    let Inline::Shape(shape) = &p.objects[0] else { panic!("no shape") };
    shape.parts[0].effects.clone()
}

fn vml(attrs: &str, child: &str) -> ShapeEffects {
    effects(&format!(r##"<w:pict><v:rect style="width:60pt;height:30pt" fillcolor="yellow" {attrs}>{child}</v:rect></w:pict>"##))
}

#[test]
fn vml_shadow_defaults_to_grey_two_points_off() {
    assert!(vml("", r#"<v:shadow color="red"/>"#).shadow.is_none(), "it isn't on");
    let s = vml("", r#"<v:shadow on="t"/>"#).shadow.unwrap();
    assert_eq!((s.dx, s.dy, s.color, s.outline), (2.0, 2.0, 0x808080FF, false));
    let s = vml("", r#"<v:shadow on="t" color="red" offset="6pt" opacity=".5"/>"#).shadow.unwrap();
    assert_eq!((s.dx, s.dy, s.color), (6.0, 2.0, 0xFF000080));
}

#[test]
fn a_thick_outline_is_in_the_vml_shadow() {
    let outline = |w: &str| vml(&format!(r#"strokeweight="{w}""#), r#"<v:shadow on="t"/>"#).shadow.unwrap().outline;
    assert!(!outline("1.25pt"));
    assert!(outline("1.5pt"));
}

#[test]
fn a_perspective_vml_shadow_goes_by_its_matrix() {
    let s = vml("", r#"<v:shadow on="t" type="perspective" matrix=",.5,,.5" origin="-.5,.5" offset="0,0"/>"#).shadow.unwrap();
    // The bottom left corner stays; the top one goes left and halfway down.
    assert_eq!(s.transform_point(0.0, 30.0, 60.0, 30.0), [0.0, 30.0]);
    assert_eq!(s.transform_point(0.0, 0.0, 60.0, 30.0), [-15.0, 15.0]);
}

#[test]
fn vml_focus_puts_the_colours_there_and_back() {
    let stops = |at: &str| {
        let e = vml("", &format!(r#"<v:fill type="gradient" color2="red" {at}/>"#));
        (e.gradient.unwrap().stops, e.gradient_blend)
    };
    let (yellow, red) = (0xFFFF00FF, 0xFF0000FF);
    let word = GradientBlend { bell: true, bright: true };
    assert_eq!(stops(""), (vec![(0.0, yellow), (1.0, red)], word));
    assert_eq!(stops(r#"focus="100%""#), (vec![(0.0, red), (1.0, yellow)], word));
    assert_eq!(stops(r#"focus="50%""#).0, [(0.0, yellow), (0.5, red), (1.0, yellow)]);
    assert_eq!(stops(r#"focus="-50%""#).0, [(0.0, red), (0.5, yellow), (1.0, red)]);
    let listed = stops(r##"colors="0 yellow;.25 #00f;1 red" focus="100%""##);
    assert_eq!(listed, (vec![(0.0, red), (0.75, 0x0000FFFF), (1.0, yellow)], GradientBlend::default()));
}

#[test]
fn a_blend_is_even_in_brightness_and_slow_at_the_ends() {
    let word = GradientBlend { bell: true, bright: true };
    // Word has b8 to bb halfway between yellow and red.
    let green = word.mix(0xFFFF00FF, 0xFF0000FF, 0.5) >> 16 & 255;
    assert!((0xB6..=0xBD).contains(&green), "{green:x}");
    assert_eq!(GradientBlend::default().mix(0x000000FF, 0xFFFFFFFF, 0.2), 0x333333FF);
}

#[test]
fn a_drawingml_shadow_has_the_outline_and_turns_unless_told_not_to() {
    let shadow = |at: &str| {
        effects(&format!(
            r#"<w:drawing><wp:inline><wp:extent cx="762000" cy="381000"/><wp:docPr id="1" name="a"/><a:graphic><a:graphicData uri="http://schemas.microsoft.com/office/word/2010/wordprocessingShape"><wps:wsp><wps:cNvSpPr/><wps:spPr>
            <a:xfrm><a:off x="0" y="0"/><a:ext cx="762000" cy="381000"/></a:xfrm><a:prstGeom prst="rect"/><a:solidFill><a:srgbClr val="FFFF00"/></a:solidFill>
            <a:effectLst><a:outerShdw dist="76200" dir="0" {at}><a:srgbClr val="FF0000"/></a:outerShdw></a:effectLst></wps:spPr><wps:bodyPr/></wps:wsp></a:graphicData></a:graphic></wp:inline></w:drawing>"#
        ))
        .shadow
        .unwrap()
    };
    let s = shadow(r#"sy="-50000" kx="2700000""#);
    assert!(s.outline && s.turns);
    assert_eq!(s.sy, -0.5);
    assert!((s.skew[0] - 1.0).abs() < 1e-4);
    assert!(!shadow(r#"rotWithShape="0""#).turns);
}
