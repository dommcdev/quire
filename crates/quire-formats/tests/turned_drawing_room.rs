//! The room turned drawings take, and groups turned as one (measured in Word).

use std::io::{Cursor, Write as _};

use quire_model::{Block, Drawing, Inline, units};

const NS: &str = r#"xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:v="urn:schemas-microsoft-com:vml" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:wps="http://schemas.microsoft.com/office/word/2010/wordprocessingShape" xmlns:wpg="http://schemas.microsoft.com/office/word/2010/wordprocessingGroup""#;

fn drawing(run: &str, mode: u32) -> Drawing {
    let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, body) in [
        ("[Content_Types].xml", r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/><Override PartName="/word/settings.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.settings+xml"/></Types>"#.to_owned()),
        ("_rels/.rels", r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#.to_owned()),
        ("word/_rels/document.xml.rels", r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/settings" Target="settings.xml"/></Relationships>"#.to_owned()),
        ("word/settings.xml", format!(r#"<w:settings {NS}><w:compat><w:compatSetting w:name="compatibilityMode" w:uri="http://schemas.microsoft.com/office/word" w:val="{mode}"/></w:compat></w:settings>"#)),
        ("word/document.xml", format!("<w:document {NS}><w:body><w:p><w:r>{run}</w:r></w:p></w:body></w:document>")),
    ] {
        z.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(body.as_bytes()).unwrap();
    }
    let doc = quire_formats::docx::read(&z.finish().unwrap().into_inner()).unwrap();
    let Block::Para(p) = &doc.body[0] else { panic!("no paragraph") };
    let Some(Inline::Shape(d)) = p.objects.first() else { panic!("no shape") };
    (**d).clone()
}

/// An in-line drawing 80×40pt.
fn inline(content: &str) -> String {
    format!(r#"<w:drawing><wp:inline><wp:extent cx="1016000" cy="508000"/><wp:docPr id="1" name="d"/><a:graphic><a:graphicData>{content}</a:graphicData></a:graphic></wp:inline></w:drawing>"#)
}

fn shape(xfrm: &str, x: i64, y: i64, w: i64, h: i64) -> String {
    let [x, y, w, h] = [x, y, w, h].map(|v| v * 12_700);
    format!(r#"<wps:wsp><wps:spPr><a:xfrm {xfrm}><a:off x="{x}" y="{y}"/><a:ext cx="{w}" cy="{h}"/></a:xfrm><a:prstGeom prst="rect"/><a:solidFill><a:srgbClr val="FF0000"/></a:solidFill></wps:spPr><wps:bodyPr/></wps:wsp>"#)
}

fn room(d: &Drawing) -> [f32; 4] {
    d.room(units::emu_to_pt(d.cx), units::emu_to_pt(d.cy))
}

#[test]
fn a_shape_nearer_to_its_side_takes_that_room() {
    let on_side = |deg: f64, mode| drawing(&inline(&shape(&format!(r#"rot="{}""#, (deg * 60_000.0) as i64), 0, 0, 80, 40)), mode).on_side();
    for (deg, side) in [(0.0, false), (44.9, false), (45.0, true), (90.0, true), (134.9, true), (135.0, false), (180.0, false), (225.0, true), (270.0, true), (315.0, false)] {
        assert_eq!(on_side(deg, 15), side, "{deg}");
    }
    assert!(on_side(90.0, 14));
    assert!(!on_side(90.0, 12));
    let d = drawing(&inline(&shape(r#"rot="5400000""#, 0, 0, 80, 40)), 15);
    assert_eq!(room(&d), [-20.0, 20.0, -20.0, 20.0]);
}

#[test]
fn a_group_is_mirrored_and_turned_as_one() {
    let group = |xfrm: &str| {
        let inner = shape("", 0, 0, 20, 10) + &shape(r#"rot="1800000""#, 50, 20, 20, 10);
        drawing(&inline(&format!(r#"<wpg:wgp><wpg:grpSpPr><a:xfrm {xfrm}><a:off x="0" y="0"/><a:ext cx="1016000" cy="508000"/><a:chOff x="0" y="0"/><a:chExt cx="1016000" cy="508000"/></a:xfrm></wpg:grpSpPr>{inner}</wpg:wgp>"#)), 15)
    };
    // Centres of its two shapes in the group's box, and how they're turned.
    for (xfrm, side, a, b) in [
        ("", false, (10.0, 5.0, 0.0), (60.0, 25.0, 30.0)),
        (r#"rot="5400000""#, true, (55.0, -10.0, 90.0), (35.0, 40.0, 120.0)),
        (r#"flipH="1""#, false, (70.0, 5.0, 0.0), (20.0, 25.0, -30.0)),
        (r#"rot="5400000" flipV="1""#, true, (25.0, -10.0, 90.0), (45.0, 40.0, 60.0)),
    ] {
        let d = group(xfrm);
        assert_eq!(d.on_side(), side);
        for (p, (x, y, rot)) in d.parts.iter().zip([a, b]) {
            let at = ((p.rect[0] + p.rect[2] / 2.0) * 80.0, (p.rect[1] + p.rect[3] / 2.0) * 40.0);
            assert!((at.0 - x).abs() < 0.05 && (at.1 - y).abs() < 0.05 && (p.rot - rot).abs() < 0.01, "{xfrm}: {at:?} {}", p.rot);
        }
    }
}

#[test]
fn a_turned_vml_shape_takes_the_room_of_its_corners() {
    let vml = |rot: i32, more: &str| room(&drawing(&format!(r#"<w:pict><v:rect style="{more}width:60pt;height:30pt;rotation:{rot}"/></w:pict>"#), 12));
    assert_eq!(vml(0, ""), [0.0; 4]);
    // In line, 67.5×57pt from its own corner; nearer its side, 57×67.5 from that box's.
    assert_eq!(vml(30, ""), [0.0, 0.0, 7.5, 27.0]);
    assert_eq!(vml(60, ""), [-15.0, 15.0, 12.0, 22.5]);
    // Floating, all around.
    assert_eq!(vml(30, "position:absolute;"), [3.75, 13.5, 3.75, 13.5]);
}
