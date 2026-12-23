//! Word takes CSS's colour names for text, underlines, fills and borders, in any case. Those it
//! doesn't know, and hex numbers of other than six digits, are automatic (measured in Word).
use std::io::{Cursor, Write};

use quire_model::{Color, Rgb, Story};

/// The colours of a paragraph's text, underline, shading and left border, all given as `v`.
fn colors(v: &str) -> [Option<Rgb>; 4] {
    let xml = format!(
        r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p><w:pPr><w:pBdr><w:left w:val="single" w:sz="4" w:space="0" w:color="{v}"/></w:pBdr><w:shd w:val="clear" w:color="auto" w:fill="{v}"/></w:pPr><w:r><w:rPr><w:color w:val="{v}"/><w:u w:val="single" w:color="{v}"/></w:rPr><w:t>x</w:t></w:r></w:p></w:body></w:document>"#
    );
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    zip.start_file("word/document.xml", zip::write::SimpleFileOptions::default()).unwrap();
    zip.write_all(xml.as_bytes()).unwrap();
    let d = quire_formats::open(&zip.finish().unwrap().into_inner(), "a.docx").unwrap();
    let p = d.para(Story::Body, &[0]).unwrap();
    let rgb = |c: Option<Color>| if let Some(Color::Rgb(c)) = c { Some(c) } else { None };
    let run = &p.runs[0].props;
    [rgb(run.color), rgb(run.underline_color), p.props.shading.flatten(), rgb(p.props.borders.and_then(|b| b.left).map(|b| b.color))]
}

#[test]
fn names_are_colors() {
    for (name, rgb) in [("darkblue", 0x00008B), ("DarkBlue", 0x00008B), ("aliceblue", 0xF0F8FF), ("yellowgreen", 0x9ACD32), ("lightgrey", 0xD3D3D3), ("#ff0000", 0xFF0000), ("abcdef", 0xABCDEF)] {
        assert_eq!(colors(name), [Some(Rgb(rgb)); 4], "{name}");
    }
}

#[test]
fn others_are_automatic() {
    for name in ["lightgray", "rebeccapurple", "grey", "windowText", "F00", "#f00", "FF000G", "none"] {
        assert_eq!(colors(name), [None; 4], "{name}");
    }
}
