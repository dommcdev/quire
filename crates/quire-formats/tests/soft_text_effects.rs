//! `w14:glow`, `w14:shadow` and `w14:reflection` are read, and kept when saving.
use std::io::{Cursor, Write};

use quire_model::Story;

#[test]
fn soft_text_effects_are_read_and_kept() {
    let fx = r#"<w14:glow w14:rad="228600"><w14:srgbClr w14:val="00B0F0"><w14:alpha w14:val="60000"/></w14:srgbClr></w14:glow><w14:shadow w14:blurRad="63500" w14:dist="12700" w14:dir="5400000" w14:sx="100000" w14:sy="-30000" w14:kx="-800400" w14:ky="0" w14:algn="bl"><w14:srgbClr w14:val="FF0000"/></w14:shadow><w14:reflection w14:blurRad="6350" w14:stA="60000" w14:stPos="0" w14:endA="900" w14:endPos="50000" w14:dist="63500" w14:dir="5400000" w14:fadeDir="5400000" w14:sx="100000" w14:sy="-100000" w14:kx="0" w14:ky="0" w14:algn="bl"/>"#;
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    zip.start_file("word/document.xml", zip::write::SimpleFileOptions::default()).unwrap();
    write!(zip, r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml"><w:body><w:p><w:r><w:rPr>{fx}</w:rPr><w:t>x</w:t></w:r></w:p></w:body></w:document>"#).unwrap();
    let doc = quire_formats::open(&zip.finish().unwrap().into_inner(), "a.docx").unwrap();
    let c = doc.para(Story::Body, &[0]).unwrap().runs[0].props.clone();
    let g = c.text_glow.unwrap();
    assert_eq!((g.radius, g.color), (18.0, 0x00B0F099));
    let s = c.text_cast.as_ref().unwrap();
    assert_eq!((s.blur, s.sy, s.ax, s.ay, s.color), (5.0, -0.3, 0.0, 1.0, 0xFF0000FF));
    assert!((s.dy - 1.0).abs() < 1e-4 && (s.skew[0] + 0.237).abs() < 0.001);
    let r = c.text_reflection.unwrap();
    assert_eq!((r.blur, r.dist, r.start, r.end, r.sy), (0.5, 5.0, [0.6, 0.0], [0.009, 0.5], -1.0));
    let saved = quire_formats::save(&doc, quire_formats::SaveFormat::Docx).unwrap();
    let back = quire_formats::open(&saved, "a.docx").unwrap();
    assert_eq!(back.para(Story::Body, &[0]).unwrap().runs[0].props, c);
}
