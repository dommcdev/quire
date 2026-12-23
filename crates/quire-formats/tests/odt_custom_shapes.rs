//! ODF custom shapes keep the outline, text box and paint they come with, saved as a Word document
//! too. (Where they and their text go is measured in Word.)

use std::io::{Cursor, Write};

use quire_model::*;

const NS: &str = r#"xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:style="urn:oasis:names:tc:opendocument:xmlns:style:1.0" xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0" xmlns:draw="urn:oasis:names:tc:opendocument:xmlns:drawing:1.0" xmlns:svg="urn:oasis:names:tc:opendocument:xmlns:svg-compatible:1.0" xmlns:fo="urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0""#;

/// A 100 by 200pt shape of this geometry.
fn shape(attrs: &str, equations: &[&str]) -> ShapePart {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let mut part = |name: &str, xml: String| {
        zip.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(xml.as_bytes()).unwrap();
    };
    let eq: String = equations.iter().enumerate().map(|(i, f)| format!(r#"<draw:equation draw:name="f{i}" draw:formula="{f}"/>"#)).collect();
    part("mimetype", "application/vnd.oasis.opendocument.text".into());
    part("content.xml", format!(
        r##"<office:document-content {NS}><office:automatic-styles><style:style style:name="g" style:family="graphic"><style:graphic-properties draw:fill-color="#ffcc00" fo:wrap-option="no-wrap" draw:textarea-vertical-align="middle"/></style:style></office:automatic-styles><office:body><office:text><text:p><draw:custom-shape text:anchor-type="paragraph" draw:style-name="g" svg:width="100pt" svg:height="200pt"><text:p>Hello</text:p><draw:enhanced-geometry svg:viewBox="0 0 21600 21600" {attrs}>{eq}</draw:enhanced-geometry></draw:custom-shape></text:p></office:text></office:body></office:document-content>"##
    ));
    let doc = quire_formats::open(&zip.finish().unwrap().into_inner(), "a.odt").unwrap();
    let again = quire_formats::open(&quire_formats::save(&doc, quire_formats::SaveFormat::Docx).unwrap(), "b.docx").unwrap();
    let read = |doc: &Document| {
        let Inline::Shape(d) = &doc.body[0].as_para().unwrap().objects[0] else { panic!("a shape") };
        d.parts[0].clone()
    };
    let (part, saved) = (read(&doc), read(&again));
    assert_eq!((part.fill, part.line, part.line_w), (Some(0xFFCC00FF), Some(0x3465A4FF), 1.0));
    assert!(part.no_wrap && saved.no_wrap && part.v_align == VAlign::Center && saved.v_align == VAlign::Center);
    match (part.effects.text_rect, saved.effects.text_rect) {
        (Some(a), Some(b)) => assert!(a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-4), "{a:?} {b:?}"),
        (a, b) => assert_eq!(a, b),
    }
    part
}

/// The points of its paths, in fractions of the shape.
fn points(p: &ShapePart) -> Vec<Vec<[f32; 2]>> {
    let Geom::Paths(paths) = &p.geom else { panic!("{:?}", p.geom) };
    let nums = |d: &str| d.split(|c: char| c.is_whitespace() || c.is_ascii_uppercase()).filter_map(|v| v.parse().ok()).collect::<Vec<f32>>();
    paths.iter().map(|(w, h, d, ..)| nums(d).chunks(2).map(|p| [p[0] / w, p[1] / h]).collect()).collect()
}

fn near(got: &[[f32; 2]], want: &[[f32; 2]]) {
    assert!(got.len() == want.len() && got.iter().zip(want).all(|(a, b)| (a[0] - b[0]).abs() < 1e-3 && (a[1] - b[1]).abs() < 1e-3), "{got:?} {want:?}");
}

#[test]
fn down_arrow() {
    let p = shape(
        r#"draw:type="down-arrow" draw:modifiers="16200 5400" draw:text-areas="?f0 0 ?f2 ?f5" draw:enhanced-path="M ?f0 0 L ?f0 ?f1 0 ?f1 10800 21600 21600 ?f1 ?f2 ?f1 ?f2 0 Z N""#,
        &["$1 ", "$0 ", "21600-$1 ", "21600-?f1 ", "?f3 *?f0 /10800", "?f1 +?f4 "],
    );
    near(&points(&p)[0], &[[0.25, 0.0], [0.25, 0.75], [0.0, 0.75], [0.5, 1.0], [1.0, 0.75], [0.75, 0.75], [0.75, 0.0]]);
    assert_eq!(p.effects.text_rect, Some([0.25, 0.0, 0.75, 0.875]));
}

#[test]
fn formulas_curves_and_stretching() {
    // Corners stay as deep as they're wide: `right` and `bottom` go with the shape's proportions.
    let p = shape(
        r#"draw:type="cube" draw:path-stretchpoint-x="10800" draw:path-stretchpoint-y="10800" draw:modifiers="5400" draw:enhanced-path="M 0 bottom L 0 ?f0 ?f1 0 right 0 Z N M ?f2 0 F N""#,
        &["top+$0 ", "left+if($0 -1,abs(-$0 ),7)", "min(right,bottom)*(sin(pi/2)+sqrt(9))/8"],
    );
    let got = points(&p);
    // (The corner is a quarter of the width, 25pt.)
    let q = if let Geom::Paths(ps) = &p.geom { (ps[0].0, ps[0].1) } else { unreachable!() };
    assert_eq!(q, (21_600.0, 43_200.0));
    near(&got[1], &[[0.5, 0.0]]);
    let ell = shape(r#"draw:type="ring" draw:enhanced-path="U 10800 10800 10800 5400 0 360 Z M 10800 0 X 0 10800 N""#, &[]);
    let got = &points(&ell)[0];
    near(&[got[0], got[3], got[6], got[9], got[12]], &[[1.0, 0.5], [0.5, 0.75], [0.0, 0.5], [0.5, 0.25], [1.0, 0.5]]);
    // The quarter leaves along x.
    near(&[got[13], got[16]], &[[0.5, 0.0], [0.0, 0.5]]);
    assert!(got[14][1] == 0.0 && got[15][0] == 0.0);
    let round = shape(r#"draw:type="round-rectangle" draw:modifiers="3600""#, &[]);
    assert_eq!(round.geom, Geom::Preset("roundRect".into(), vec![("adj".into(), 16_667)]));
}
