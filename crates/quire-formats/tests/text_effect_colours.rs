//! Colours of Word's text effects: `w14:alpha` is how see-through they are, tints and shades mix
//! light, and more saturation than there is goes past the brightest. Measured in Word.
use std::io::{Cursor, Write};

use quire_model::*;

fn props(fx: &str) -> CharProps {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    zip.start_file("word/document.xml", zip::write::SimpleFileOptions::default()).unwrap();
    write!(zip, r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml"><w:body><w:p><w:r><w:rPr>{fx}</w:rPr><w:t>x</w:t></w:r></w:p></w:body></w:document>"#).unwrap();
    let doc = quire_formats::open(&zip.finish().unwrap().into_inner(), "a.docx").unwrap();
    (*doc.para(Story::Body, &[0]).unwrap().runs[0].props).clone()
}

#[track_caller]
fn colour(from: &str, mods: &[(&str, u32)], is: [i32; 3]) {
    let mods: String = mods.iter().map(|(m, v)| format!(r#"<w14:{m} w14:val="{v}"/>"#)).collect();
    let fill = props(&format!(r#"<w14:textFill><w14:solidFill><w14:srgbClr w14:val="{from}">{mods}</w14:srgbClr></w14:solidFill></w14:textFill>"#)).text_fill.unwrap();
    let got = [fill.color.0 >> 16, fill.color.0 >> 8 & 255, fill.color.0 & 255].map(|c| c as i32);
    assert_eq!(got, is);
}

#[test]
fn colours_change_as_in_word() {
    colour("F79646", &[("shade", 50_000)], [182, 109, 49]);
    colour("F79646", &[("shade", 50_000), ("satMod", 190_000)], [241, 103, 0]);
    colour("F79646", &[("tint", 77_000)], [249, 181, 144]);
    colour("F79646", &[("tint", 77_000), ("satMod", 180_000)], [255, 170, 101]);
    colour("4F81BD", &[("satMod", 300_000)], [0, 119, 255]);
    colour("F79646", &[("lumMod", 60_000), ("lumOff", 40_000)], [250, 192, 144]);
    // Halves go either way, as Word counts in 100,000ths of linear light.
    colour("4F81BD", &[("lumMod", 75_000), ("lumOff", 25_000)], [123, 161, 205]);
    colour("FFFFFF", &[("lumMod", 50_000)], [127, 127, 127]);
    colour("210E72", &[("satMod", 200_000)], [2, 0, 164]);
    colour("ED7D31", &[("shade", 50_000), ("satMod", 350_000)], [255, 56, 0]);
}

#[test]
fn outlines_and_fills_are_read() {
    let c = props(r#"<w14:textOutline w14:w="12700" w14:cap="rnd" w14:cmpd="thickThin"><w14:gradFill><w14:gsLst><w14:gs w14:pos="70000"><w14:srgbClr w14:val="0000FF"/></w14:gs><w14:gs w14:pos="0"><w14:srgbClr w14:val="FF0000"><w14:alpha w14:val="20000"/></w14:srgbClr></w14:gs></w14:gsLst><w14:lin w14:ang="5400000" w14:scaled="1"/></w14:gradFill><w14:prstDash w14:val="sysDot"/><w14:miter w14:lim="0"/></w14:textOutline><w14:textFill><w14:noFill/></w14:textFill>"#);
    let s = c.text_stroke.unwrap();
    assert_eq!(s.pen, TextPen { compound: LineCompound::ThickThin, dash: LineDash::SysDot, cap: PenEnd::Round, join: PenEnd::Sharp });
    let g = s.gradient.unwrap();
    assert_eq!(g.stops, [(0.0, 0xFF0000CC), (0.7, 0x0000FFFF)]);
    assert_eq!(g.shape, GradientShape::Linear { angle: 90.0, scaled: true });
    assert_eq!(c.text_fill.unwrap().alpha, 0.0);
}
