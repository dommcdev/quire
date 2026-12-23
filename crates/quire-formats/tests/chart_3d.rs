//! 3-D bars lean back by the sines of the turns, 3-D pies are discs seen from above, and charts have
//! gradients (measured in Word).
use std::io::{Cursor, Write};

use quire_model::{Geom, GradientPath, Inline, ShapePart, Story};

const C: &str = r#"xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships""#;

/// The parts of a 400 by 200pt chart whose plot area holds `plot`, seen from `view`, with `tail`
/// after the chart.
fn parts(view: &str, plot: &str, tail: &str) -> Vec<ShapePart> {
    let (w, h) = (400, 200);
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opt = zip::write::SimpleFileOptions::default();
    let mut add = |name: &str, xml: String| {
        zip.start_file(name, opt).unwrap();
        zip.write_all(xml.as_bytes()).unwrap();
    };
    add("word/document.xml", format!(r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" {C}><w:body><w:p><w:r><w:drawing><wp:inline><wp:extent cx="{}" cy="{}"/><wp:docPr id="1" name="c"/><a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/chart"><c:chart r:id="c"/></a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p></w:body></w:document>"#, w * 12700, h * 12700));
    add("word/_rels/document.xml.rels", r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="c" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/chart" Target="charts/chart1.xml"/></Relationships>"#.into());
    add("word/charts/chart1.xml", format!("<c:chartSpace {C}><c:chart>{view}<c:plotArea>{plot}</c:plotArea></c:chart>{tail}</c:chartSpace>"));
    let doc = quire_formats::open(&zip.finish().unwrap().into_inner(), "a.docx").unwrap();
    let Inline::Shape(sh) = &doc.para(Story::Body, &[0]).unwrap().objects[0] else { panic!("expected a chart") };
    sh.parts.clone()
}


/// The corners of a part's outline, in points.
fn corners(p: &ShapePart) -> Vec<[f32; 2]> {
    let Geom::Paths(g) = &p.geom else { return Vec::new() };
    let n: Vec<f32> = g[0].2.split(|c: char| c.is_ascii_alphabetic() || c == ' ').filter_map(|n| n.parse().ok()).collect();
    n.chunks_exact(2).map(|c| [c[0], c[1]]).collect()
}

fn view(turns: [i32; 2], more: &str) -> String {
    format!(r#"<c:view3D><c:rotX val="{}"/><c:rotY val="{}"/>{more}</c:view3D>"#, turns[0], turns[1])
}

const RED: &str = r#"<c:spPr><a:solidFill><a:srgbClr val="FF0000"/></a:solidFill></c:spPr>"#;

fn bars(view: &str, dir: &str) -> Vec<ShapePart> {
    let ser = format!(r#"<c:ser>{RED}<c:cat><c:strLit><c:pt idx="0"><c:v>A</c:v></c:pt><c:pt idx="1"><c:v>B</c:v></c:pt></c:strLit></c:cat><c:val><c:numLit><c:pt idx="0"><c:v>2</c:v></c:pt><c:pt idx="1"><c:v>1</c:v></c:pt></c:numLit></c:val></c:ser>"#);
    parts(view, &format!(r#"<c:bar3DChart><c:barDir val="{dir}"/><c:grouping val="clustered"/>{ser}<c:gapWidth val="100"/><c:axId val="1"/><c:axId val="2"/></c:bar3DChart><c:catAx><c:axId val="1"/></c:catAx><c:valAx><c:axId val="2"/></c:valAx>"#), "")
}

#[test]
fn bars_are_as_deep_as_wide_and_lean_by_the_sines_of_the_turns() {
    for dir in ["col", "bar"] {
        let p = bars(&view([15, 20], r#"<c:rAngAx val="1"/>"#), dir);
        // A side, a top and a front, by how light they are.
        let face = |c: u32| p.iter().find(|p| p.fill == Some(c)).map(corners).unwrap_or_else(|| panic!("{c:08x}"));
        let (top, side, front) = (face(0xC100_00FF), face(0xA300_00FF), face(0xFF00_00FF));
        let wide = if dir == "col" { front[1][0] - front[0][0] } else { front[2][1] - front[1][1] };
        let [dx, dy] = [top[2][0] - top[1][0], top[1][1] - top[2][1]];
        assert!((dx - wide * 20f32.to_radians().sin()).abs() < 0.1 && (dy - wide * 15f32.to_radians().sin()).abs() < 0.1, "{dir} {wide} {dx} {dy}");
        assert_eq!(side[0][0], front[1][0]);
    }
}

#[test]
fn bars_without_right_angles_or_turns_are_flat() {
    let p = bars(&view([0, 0], r#"<c:rAngAx val="1"/>"#), "col");
    assert!(p.iter().all(|p| !matches!(p.fill, Some(0xC100_00FF | 0xA300_00FF))));
}

#[test]
fn pies_are_discs_seen_from_above() {
    let ser = format!(r#"<c:ser>{RED}<c:cat><c:strLit><c:pt idx="0"><c:v>A</c:v></c:pt></c:strLit></c:cat><c:val><c:numLit><c:pt idx="0"><c:v>1</c:v></c:pt></c:numLit></c:val></c:ser>"#);
    let p = parts(&view([30, 0], r#"<c:perspective val="30"/>"#), &format!("<c:pie3DChart>{ser}</c:pie3DChart>"), "");
    let size = |points: Vec<[f32; 2]>| {
        let end = |k: usize, f: fn(f32, f32) -> f32| points.iter().map(|p| p[k]).reduce(f).unwrap();
        [end(0, f32::max) - end(0, f32::min), end(1, f32::max) - end(1, f32::min)]
    };
    let [w, top] = size(p.iter().filter(|p| p.fill == Some(0xFF00_00FF)).flat_map(corners).collect());
    let [_, h] = size(p.iter().flat_map(corners).collect());
    // Word: 381.8 wide, its top 178.6 high of 223.5.
    assert!((top / w - 178.6 / 381.8).abs() < 0.005 && (h / w - 223.5 / 381.8).abs() < 0.005, "{w} {top} {h}");
    // Darker on the right.
    assert!(p.iter().any(|p| p.fill == Some(0x6300_00FF)));
}

#[test]
fn charts_have_gradients_and_shades_mix_in_linear_light() {
    let stops = r#"<a:gs pos="0"><a:srgbClr val="4F81BD"><a:shade val="51000"/><a:satMod val="130000"/></a:srgbClr></a:gs><a:gs pos="100000"><a:srgbClr val="4F81BD"><a:tint val="50000"/></a:srgbClr></a:gs>"#;
    let p = parts("", r#"<c:barChart><c:ser/></c:barChart>"#, &format!(r#"<c:spPr><a:gradFill><a:gsLst>{stops}</a:gsLst><a:path path="circle"/></a:gradFill></c:spPr>"#));
    assert_eq!(p[0].effects.gradient_path, Some(GradientPath::Circle));
    assert_eq!(p[0].effects.gradient.as_ref().unwrap().stops, [(0.0, 0x2C5D_98FF), (1.0, 0xC2CD_E1FF)]);
}
