use quire_model::numbering::PictureBullet;
use std::io::{Cursor, Write};

const R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

fn png(w: u32, h: u32) -> Vec<u8> {
    let mut png = Cursor::new(Vec::new());
    image::DynamicImage::new_rgb8(w, h).write_to(&mut png, image::ImageFormat::Png).unwrap();
    png.into_inner()
}

/// A list whose bullet is a 20 by 10 pt shape with this inside.
fn docx(data: &str) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let numbering = format!(
        r##"<w:numbering xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:r="{R}" xmlns:v="urn:schemas-microsoft-com:vml" xmlns:o="urn:schemas-microsoft-com:office:office">
          <w:numPicBullet w:numPicBulletId="3"><w:pict><v:shape id="b" type="#_x0000_t75" style="width:20pt;height:10pt" o:bullet="t">{data}</v:shape></w:pict></w:numPicBullet>
          <w:abstractNum w:abstractNumId="1">
            <w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="bullet"/><w:lvlText w:val="o"/><w:lvlPicBulletId w:val="3"/><w:lvlJc w:val="left"/></w:lvl>
            <w:lvl w:ilvl="1"><w:start w:val="1"/><w:numFmt w:val="bullet"/><w:lvlText w:val="o"/><w:lvlJc w:val="left"/></w:lvl>
          </w:abstractNum><w:num w:numId="1"><w:abstractNumId w:val="1"/></w:num></w:numbering>"##
    );
    let rels = |ty: &str, target: &str| format!(r#"<Relationships><Relationship Id="rId1" Type="{R}/{ty}" Target="{target}"/></Relationships>"#).into_bytes();
    for (name, data) in [
        ("[Content_Types].xml", br#"<Types><Default Extension="xml" ContentType="application/xml"/><Default Extension="png" ContentType="image/png"/></Types>"#.to_vec()),
        ("word/_rels/document.xml.rels", rels("numbering", "numbering.xml")),
        ("word/document.xml", br#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p/></w:body></w:document>"#.to_vec()),
        ("word/numbering.xml", numbering.into_bytes()),
        ("word/_rels/numbering.xml.rels", rels("image", "media/bullet.png")),
        ("word/media/bullet.png", png(10, 10)),
    ] {
        zip.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(&data).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

fn bullets(bytes: &[u8]) -> Vec<Option<PictureBullet>> {
    quire_formats::open(bytes, "b.docx").unwrap().numbering.abstracts[0].levels.iter().map(|l| l.picture.clone()).collect()
}

/// Measured in Word: the size counts against the picture's own, here 7.5 pt square.
#[test]
fn a_levels_picture_bullet_is_read_and_kept() {
    let bytes = docx(r#"<v:imagedata r:id="rId1"/>"#);
    let read = bullets(&bytes);
    let bullet = read[0].as_ref().expect("a picture");
    assert_eq!(bullet.media.as_deref(), Some("bullet.png"));
    assert!((bullet.scale[0] - 20.0 / 7.5).abs() < 0.01 && (bullet.scale[1] - 10.0 / 7.5).abs() < 0.01, "{:?}", bullet.scale);
    assert_eq!(read[1], None);

    // A level that has to be written anew still has it.
    let mut doc = quire_formats::open(&bytes, "b.docx").unwrap();
    let list = &mut std::sync::Arc::make_mut(&mut doc.numbering).abstracts[0];
    list.source_xml = None;
    list.levels[0].source_xml = None;
    assert_eq!(bullets(&quire_formats::docx::write(&doc).unwrap()), read);
}

#[test]
fn a_bullet_with_no_picture_keeps_its_room() {
    assert_eq!(bullets(&docx(""))[0], Some(PictureBullet { id: 3, media: None, scale: [1.0; 2] }));
}
