//! VML WordArt: what a shape's type says of its text path holds for the shape, letters go between
//! the lines of its path or along one, and WordArt in a group is WordArt too (measured in Word).

use std::io::{Cursor, Write};
use std::sync::Arc;

use quire_model::{Align, Drawing, Geom, Inline, Story, TextPath, Wrap};

fn drawing(pict: &str) -> Arc<Drawing> {
    let xml = format!(
        r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:v="urn:schemas-microsoft-com:vml" xmlns:o="urn:schemas-microsoft-com:office:office" xmlns:w10="urn:schemas-microsoft-com:office:word"><w:body><w:p><w:r><w:pict>{pict}</w:pict></w:r></w:p></w:body></w:document>"#
    );
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    zip.start_file("word/document.xml", zip::write::SimpleFileOptions::default()).unwrap();
    zip.write_all(xml.as_bytes()).unwrap();
    let doc = quire_formats::open(&zip.finish().unwrap().into_inner(), "a.docx").unwrap();
    let Inline::Shape(d) = &doc.para(Story::Body, &[0]).unwrap().objects[0] else { panic!("a shape") };
    d.clone()
}

fn path(d: &Drawing, part: usize) -> Arc<TextPath> {
    d.parts[part].effects.text_path.clone().expect("a text path")
}

const ARCH: &str = r#"<v:shapetype id="t" coordsize="21600,21600" path="al10800,10800,10800,10800,11796480,-11796480e"><v:textpath on="t" style="v-text-kern:t" fitpath="t"/></v:shapetype>"#;

#[test]
fn the_types_text_settings_hold_for_the_shape() {
    let d = drawing(&format!(r##"{ARCH}<v:shape type="#t" style="width:100pt;height:50pt"><v:textpath string="HOH"/></v:shape>"##));
    let p = path(&d, 0);
    assert!(p.fit && p.runs_along() && !p.trim && p.align == Align::Center);
    assert_eq!(d.parts[0].text[0].as_para().unwrap().runs[0].props.kern, Some(1));
    // The arch goes from the left end over the top: anticlockwise angles, here a negative sweep.
    let Geom::Paths(lines) = &p.lines else { panic!() };
    let points: Vec<f32> = lines[0].2.split(|c: char| c == 'M' || c == 'L' || c == ' ').filter_map(|v| v.parse().ok()).collect();
    let mid = points.len() / 4 * 2;
    assert!(points[0].abs() < 1.0 && (points[1] - 10_800.0).abs() < 1.0);
    assert!((points[mid] - 10_800.0).abs() < 200.0 && points[mid + 1] < 10.0, "{} {}", points[mid], points[mid + 1]);
}

#[test]
fn curves_and_quarter_ellipses_are_lines_to_stretch_between() {
    // The `can` and `curve` types' paths.
    for lines in ["m,qy10800,3086,21600,m,18514qy10800,21600,21600,18514e", "m,6894c7200,4596,14400,4596,21600,6894m,21600r21600,e"] {
        let d = drawing(&format!(
            r##"<v:shapetype id="t" coordsize="21600,21600" path="{lines}"/><v:shape type="#t" style="width:100pt;height:50pt"><v:textpath trim="t" string="HOH"/></v:shape>"##
        ));
        let p = path(&d, 0);
        let Geom::Paths(l) = &p.lines else { panic!() };
        assert!(l[0].2.contains('C') && !p.runs_along() && p.trim, "{lines}");
    }
}

#[test]
fn wordart_in_a_group_and_wrapped_wordart() {
    let d = drawing(&format!(
        r##"<v:group style="width:200pt;height:100pt" coordorigin="0,0" coordsize="200,100"><v:rect style="position:absolute;left:0;top:0;width:200;height:100"/>{ARCH}<v:shape type="#t" style="position:absolute;left:50;top:25;width:100;height:50"><v:textpath string="HOH"/></v:shape></v:group>"##
    ));
    assert_eq!(d.parts[1].rect, [0.25, 0.25, 0.5, 0.5]);
    assert!(path(&d, 1).fit);
    let d = drawing(r#"<v:shape style="position:absolute;width:100pt;height:50pt"><v:textpath string="HOH"/><w10:wrap type="square"/></v:shape>"#);
    assert_eq!(d.anchor.as_ref().unwrap().wrap, Wrap::Square);
}
