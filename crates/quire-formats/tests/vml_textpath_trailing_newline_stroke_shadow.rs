use quire_model::{Block, Inline, Rgb, Story};
use std::io::{Cursor, Write};

fn open_body(body: &str) -> quire_model::Document {
    let xml = format!(
        r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"
        xmlns:v="urn:schemas-microsoft-com:vml">
        <w:body>{body}</w:body></w:document>"#
    );
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    zip.start_file("word/document.xml", zip::write::SimpleFileOptions::default()).unwrap();
    zip.write_all(xml.as_bytes()).unwrap();
    quire_formats::open(&zip.finish().unwrap().into_inner(), "test.docx").unwrap()
}

#[test]
fn vml_textpath_strips_one_trailing_newline_and_applies_stroke_and_shadow() {
    // Measured in Word:
    // - A single trailing newline in v:textpath/@string ("ABCD\n") is stripped (1 line, same height
    //   as "ABCD"), while two trailing newlines ("ABCD\n\n") leave one empty line.
    // - VML WordArt is outlined by default (0.75pt black) unless stroked="f", honoring explicit
    //   strokecolor and strokeweight (".53mm" = 1.50pt = 19050 EMU).
    // - <v:shadow on="t" color="#900"/> offsets by (2pt, 2pt) by default (scaled by 1/0.62 to match
    //   text_effects's 0.62 factor), and honors explicit offset="5pt,3pt".
    let doc = open_body(
        r##"
        <w:p><w:r><w:pict><v:shape style="width:180pt;height:72pt" fillcolor="#06c" stroked="t" strokecolor="#9cf" strokeweight=".53mm">
            <v:shadow on="t" type="single" color="#900" obscured="f"/>
            <v:textpath on="t" style="font-family:&quot;Impact&quot;" string="ABCD&#xA;"/>
        </v:shape></w:pict></w:r></w:p>
        <w:p><w:r><w:pict><v:shape style="width:180pt;height:72pt" fillcolor="#06c">
            <v:textpath on="t" string="EF&#xA;&#xA;"/>
        </v:shape></w:pict></w:r></w:p>
        <w:p><w:r><w:pict><v:shape style="width:180pt;height:72pt" fillcolor="#06c" stroked="f">
            <v:shadow on="t" color="#900" offset="5pt,3pt"/>
            <v:textpath on="t" string="GH"/>
        </v:shape></w:pict></w:r></w:p>
        "##,
    );

    // 1. Single trailing newline stripped, explicit stroke, default 2pt,2pt shadow.
    let Inline::Shape(s0) = &doc.para(Story::Body, &[0]).unwrap().objects[0] else { panic!() };
    let Block::Para(p0) = &s0.parts[0].text[0] else { panic!() };
    assert_eq!(p0.text, "ABCD");
    let st0 = p0.runs[0].props.text_stroke.clone().expect("explicit stroke");
    assert_eq!(st0.color, Some(Rgb(0x99CCFF)));
    assert!((st0.width as f32 / 12_700.0 - 1.5).abs() < 0.05, "stroke width pt={}", st0.width as f32 / 12_700.0);
    let sh0 = p0.runs[0].props.text_shadow.expect("default shadow");
    assert_eq!(sh0.color, Rgb(0x990000));
    let d0 = sh0.dist as f32 / 12_700.0 * 0.62;
    assert!((d0 - 2.0f32.hypot(2.0)).abs() < 0.05, "shadow dist={d0}");
    assert!((sh0.dir - 45.0).abs() < 0.1, "shadow dir={}", sh0.dir);

    // 2. Two trailing newlines leave one trailing newline; default stroke is 0.75pt black.
    let Inline::Shape(s1) = &doc.para(Story::Body, &[1]).unwrap().objects[0] else { panic!() };
    let Block::Para(p1) = &s1.parts[0].text[0] else { panic!() };
    assert_eq!(p1.text, "EF\n");
    let st1 = p1.runs[0].props.text_stroke.clone().expect("default stroke");
    assert_eq!(st1.color, Some(Rgb(0)));
    assert_eq!(st1.width, 9_525);
    assert!(p1.runs[0].props.text_shadow.is_none());

    // 3. stroked="f" suppresses outline; explicit shadow offset="5pt,3pt".
    let Inline::Shape(s2) = &doc.para(Story::Body, &[2]).unwrap().objects[0] else { panic!() };
    let Block::Para(p2) = &s2.parts[0].text[0] else { panic!() };
    assert!(p2.runs[0].props.text_stroke.is_none());
    let sh2 = p2.runs[0].props.text_shadow.expect("explicit offset shadow");
    let d2 = sh2.dist as f32 / 12_700.0 * 0.62;
    let dx2 = d2 * sh2.dir.to_radians().cos();
    let dy2 = d2 * sh2.dir.to_radians().sin();
    assert!((dx2 - 5.0).abs() < 0.05 && (dy2 - 3.0).abs() < 0.05, "shadow ({dx2}, {dy2})");
}
