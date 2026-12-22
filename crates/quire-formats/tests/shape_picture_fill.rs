//! How a picture fills a shape (measured in Word): `frame` and `a:stretch` stretch it, `tile` and
//! `a:tile` repeat it at its own resolution's size from the shape's corner; a `v:fill` of another
//! type paints no picture.

use std::io::{Cursor, Write};

use quire_model::*;

/// A 48x32 picture, at `dpi`.
fn png(dpi: Option<u32>) -> Vec<u8> {
    let mut png = Cursor::new(Vec::new());
    image::DynamicImage::new_rgb8(48, 32).write_to(&mut png, image::ImageFormat::Png).unwrap();
    let mut png = png.into_inner();
    if let Some(dpi) = dpi {
        // `pHYs` after the header, in pixels per metre (its checksum isn't looked at).
        let n = (dpi as f32 / 0.0254).round() as u32;
        let chunk = [&9u32.to_be_bytes()[..], b"pHYs", &n.to_be_bytes(), &n.to_be_bytes(), &[1], &[0; 4]].concat();
        png.splice(33..33, chunk);
    }
    png
}

fn part(shape: &str, dpi: Option<u32>) -> ShapePart {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opts = zip::write::SimpleFileOptions::default();
    let document = format!(
        r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:v="urn:schemas-microsoft-com:vml" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:wps="http://schemas.microsoft.com/office/word/2010/wordprocessingShape"><w:body><w:p><w:r>{shape}</w:r></w:p></w:body></w:document>"#
    );
    let files: [(&str, &[u8]); 5] = [
        ("[Content_Types].xml", br#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="png" ContentType="image/png"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>"#),
        ("_rels/.rels", br#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#),
        ("word/_rels/document.xml.rels", br#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="media/tile.png"/></Relationships>"#),
        ("word/document.xml", document.as_bytes()),
        ("word/media/tile.png", &png(dpi)),
    ];
    for (name, data) in files {
        zip.start_file(name, opts).unwrap();
        zip.write_all(data).unwrap();
    }
    let doc = quire_formats::open(&zip.finish().unwrap().into_inner(), "fill.docx").unwrap();
    let Block::Para(p) = &doc.body[0] else { panic!("a paragraph") };
    let Some(Inline::Shape(d)) = p.objects.first() else { panic!("a shape") };
    d.parts[0].clone()
}

fn vml(fill: &str, dpi: Option<u32>) -> ShapePart {
    part(&format!(r#"<w:pict><v:rect style="position:absolute;width:200pt;height:120pt"><v:fill r:id="rId2" {fill}/></v:rect></w:pict>"#), dpi)
}

fn dml(fill: &str) -> PictureFill {
    let shape = format!(
        r#"<w:drawing><wp:inline><wp:extent cx="2540000" cy="1524000"/><a:graphic><a:graphicData uri="http://schemas.microsoft.com/office/word/2010/wordprocessingShape"><wps:wsp><wps:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="2540000" cy="1524000"/></a:xfrm><a:prstGeom prst="rect"/><a:blipFill rotWithShape="1"><a:blip r:embed="rId2"/>{fill}</a:blipFill></wps:spPr><wps:bodyPr/></wps:wsp></a:graphicData></a:graphic></wp:inline></w:drawing>"#
    );
    let part = part(&shape, Some(96));
    assert!(part.image.is_some());
    part.effects.picture
}

fn close(tile: PictureTile, size: [f32; 2], at: [f32; 2], by: [f32; 2]) {
    for (got, word) in [(tile.size, size), (tile.at, at), (tile.by, by)] {
        assert!((got[0] - word[0]).abs() < 0.02 && (got[1] - word[1]).abs() < 0.02, "{tile:?}: {got:?}, Word {word:?}");
    }
}

#[test]
fn vml_fills() {
    for (dpi, size) in [(Some(96), [36.0, 24.0]), (None, [36.0, 24.0]), (Some(200), [17.28, 11.52])] {
        let p = vml(r#"type="tile""#, dpi);
        assert_eq!((p.image.as_deref(), p.fill), (Some("tile.png"), None));
        assert!(p.effects.picture.upright);
        close(p.effects.picture.tile.unwrap(), size, [0.0; 2], [0.0; 2]);
    }
    let sized = vml(r#"type="tile" size="60pt,20pt" rotate="t" opacity=".5""#, None).effects.picture;
    close(sized.tile.unwrap(), [60.0, 20.0], [0.0; 2], [0.0; 2]);
    assert!(!sized.upright && (sized.transparency - 0.5).abs() < 0.01);
    // A quarter into the shape, less a quarter of the tile.
    let moved = vml(r#"type="tile" origin=".25,.25" position=".25,.25""#, None).effects.picture;
    close(moved.tile.unwrap(), [36.0, 24.0], [0.25; 2], [-9.0, -6.0]);

    let frame = vml(r#"type="frame""#, None);
    assert!(frame.image.is_some() && frame.effects.picture.tile.is_none());
    for other in ["", r#"type="solid""#] {
        let p = vml(other, None);
        assert_eq!((p.image, p.fill), (None, Some(0xFFFF_FFFF)), "{other}");
    }
}

#[test]
fn dml_fills() {
    let tile = |attrs: &str| dml(&format!("<a:tile {attrs}/>")).tile.unwrap();
    close(tile(r#"tx="127000" ty="63500" sx="50000" sy="25000" algn="tl""#), [18.0, 6.0], [0.0; 2], [10.0, 5.0]);
    close(tile(r#"algn="ctr""#), [36.0, 24.0], [0.5; 2], [-18.0, -12.0]);
    close(tile(r#"algn="br""#), [36.0, 24.0], [1.0; 2], [-36.0, -24.0]);
    close(tile(r#"algn="t""#), [36.0, 24.0], [0.5, 0.0], [-18.0, 0.0]);
    let stretched = dml(r#"<a:srcRect l="25000"/><a:stretch><a:fillRect l="10000" r="-10000"/></a:stretch>"#);
    assert_eq!(stretched, PictureFill { inset: [0.1, 0.0, -0.1, 0.0], crop: [0.25, 0.0, 0.0, 0.0], ..Default::default() });
}
