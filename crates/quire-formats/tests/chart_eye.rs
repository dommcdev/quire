//! 3-D columns whose axes aren't at right angles are seen by an eye, and rows of them make a chart
//! flatter (places measured in Word).
use std::io::{Cursor, Write};

use quire_model::{Geom, Inline, Story};

const C: &str = r#"xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships""#;

/// The corners of the parts filled with `color` in a 500 by 400pt chart of two rows of five columns,
/// with a green back wall and red bars.
fn corners(view: &str, color: u32) -> Vec<Vec<[f32; 2]>> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let mut add = |name: &str, xml: String| {
        zip.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(xml.as_bytes()).unwrap();
    };
    let fill = |c: &str| format!(r#"<c:spPr><a:solidFill><a:srgbClr val="{c}"/></a:solidFill></c:spPr>"#);
    let values: String = (0..5).map(|i| format!(r#"<c:pt idx="{i}"><c:v>{}</c:v></c:pt>"#, 1 + i % 3)).collect();
    let ser = format!("<c:ser>{}<c:val><c:numLit>{values}</c:numLit></c:val></c:ser>", fill("FF0000")).repeat(2);
    let axis = |name: &str, id: u8| format!(r#"<c:{name}><c:axId val="{id}"/><c:delete val="1"/></c:{name}>"#);
    add("word/document.xml", format!(r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" {C}><w:body><w:p><w:r><w:drawing><wp:inline><wp:extent cx="6350000" cy="5080000"/><wp:docPr id="1" name="c"/><a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/chart"><c:chart r:id="c"/></a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p></w:body></w:document>"#));
    add("word/_rels/document.xml.rels", r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="c" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/chart" Target="charts/chart1.xml"/></Relationships>"#.into());
    add("word/charts/chart1.xml", format!(r#"<c:chartSpace {C}><c:chart><c:view3D><c:rotX val="15"/><c:rotY val="20"/>{view}</c:view3D><c:backWall>{}</c:backWall><c:plotArea><c:bar3DChart><c:barDir val="col"/><c:grouping val="standard"/>{ser}<c:axId val="1"/><c:axId val="2"/></c:bar3DChart>{}{}</c:plotArea></c:chart></c:chartSpace>"#, fill("00FF00"), axis("catAx", 1), axis("valAx", 2)));
    let doc = quire_formats::open(&zip.finish().unwrap().into_inner(), "a.docx").unwrap();
    let Inline::Shape(sh) = &doc.para(Story::Body, &[0]).unwrap().objects[0] else { panic!("expected a chart") };
    let outline = |g: &Geom| {
        let Geom::Paths(g) = g else { return Vec::new() };
        let n: Vec<f32> = g[0].2.split(|c: char| c.is_ascii_alphabetic() || c == ' ').filter_map(|n| n.parse().ok()).collect();
        n.chunks_exact(2).map(|c| [c[0], c[1]]).collect()
    };
    sh.parts.iter().filter(|p| p.fill == Some(color)).map(|p| outline(&p.geom)).collect()
}

fn near(got: &[[f32; 2]], word: [[f32; 2]; 4]) {
    let off = got.iter().zip(&word).flat_map(|(a, b)| [(a[0] - b[0]).abs(), (a[1] - b[1]).abs()]).fold(0.0, f32::max);
    assert!(got.len() == 4 && off < 1.0, "{got:?}, in Word {word:?}");
}

#[test]
fn an_eye_sees_what_is_further_away_smaller() {
    let eye = |far: &str| format!(r#"<c:rAngAx val="0"/><c:perspective val="{far}"/>"#);
    near(&corners(&eye("30"), 0x00FF_00FF)[0], [[99.1, 237.8], [474.1, 278.1], [481.9, 83.6], [94.1, 59.4]]);
    near(&corners(&eye("60"), 0x00FF_00FF)[0], [[117.1, 220.6], [466.1, 259.1], [481.9, 67.8], [109.1, 58.4]]);
    // The row at the back is drawn first, and is smaller.
    let fronts = corners(&eye("60"), 0xFF00_00FF);
    let wide = |p: &[[f32; 2]]| p.iter().map(|p| p[0]).fold(0.0, f32::max) - p.iter().map(|p| p[0]).fold(500.0, f32::min);
    assert_eq!(fronts.len(), 10);
    assert!(fronts[..5].iter().zip(&fronts[5..]).all(|(back, front)| wide(back) < wide(front)));
}

#[test]
fn axes_are_at_right_angles_unless_the_view_says_not() {
    let back = &corners("", 0x00FF_00FF)[0];
    let [w, h] = [back[2][0] - back[0][0], back[2][1] - back[0][1]];
    assert!((h / w - 0.4752).abs() < 0.003, "{w} {h}");
}
