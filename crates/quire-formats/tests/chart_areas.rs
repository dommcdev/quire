//! Area charts and stacked lines: each series goes on from the running sum of those before, areas
//! are labelled in their middle, and blanks are zeros unless they're gaps in a line (measured in Word).
use std::io::{Cursor, Write};

use quire_model::{Block, Geom, Inline, ShapePart, Story};

const C: &str = r#"xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships""#;

/// The parts of a 400 by 200pt chart whose plot area holds `plot`, before `tail`.
fn parts(plot: &str, tail: &str) -> Vec<ShapePart> {
    let (w, h) = (400, 200);
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opt = zip::write::SimpleFileOptions::default();
    let mut add = |name: &str, xml: String| {
        zip.start_file(name, opt).unwrap();
        zip.write_all(xml.as_bytes()).unwrap();
    };
    add("word/document.xml", format!(r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" {C}><w:body><w:p><w:r><w:drawing><wp:inline><wp:extent cx="{}" cy="{}"/><wp:docPr id="1" name="c"/><a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/chart"><c:chart r:id="c"/></a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p></w:body></w:document>"#, w * 12700, h * 12700));
    add("word/_rels/document.xml.rels", r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="c" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/chart" Target="charts/chart1.xml"/></Relationships>"#.into());
    add("word/charts/chart1.xml", format!("<c:chartSpace {C}><c:chart><c:plotArea>{plot}</c:plotArea>{tail}</c:chart></c:chartSpace>"));
    let doc = quire_formats::open(&zip.finish().unwrap().into_inner(), "a.docx").unwrap();
    let Inline::Shape(sh) = &doc.para(Story::Body, &[0]).unwrap().objects[0] else { panic!("expected a chart") };
    sh.parts.clone()
}

/// A chart group of two series over three categories, with labels and points on the plot's edges.
fn chart(kind: &str, grouping: &str, series: [[Option<i32>; 3]; 2], blanks: &str) -> Vec<ShapePart> {
    let sers: String = series
        .iter()
        .map(|vals| {
            let pts: String = vals.iter().enumerate().filter_map(|(i, v)| v.map(|v| format!(r#"<c:pt idx="{i}"><c:v>{v}</c:v></c:pt>"#))).collect();
            let cats: String = (0..3).map(|i| format!(r#"<c:pt idx="{i}"><c:v>Name {i}</c:v></c:pt>"#)).collect();
            format!(r#"<c:ser><c:marker><c:symbol val="none"/></c:marker><c:cat><c:strLit>{cats}</c:strLit></c:cat><c:val><c:numLit>{pts}</c:numLit></c:val><c:smooth val="0"/></c:ser>"#)
        })
        .collect();
    parts(
        &format!(r#"<c:{kind}><c:grouping val="{grouping}"/>{sers}<c:dLbls><c:showVal val="1"/></c:dLbls><c:axId val="1"/><c:axId val="2"/></c:{kind}><c:catAx><c:axId val="1"/></c:catAx><c:valAx><c:axId val="2"/><c:crossBetween val="midCat"/></c:valAx>"#),
        &format!(r#"<c:dispBlanksAs val="{blanks}"/>"#),
    )
}

/// The middle of each text of the chart, in points.
fn texts(parts: &[ShapePart]) -> Vec<(String, f32, f32)> {
    let text = |p: &ShapePart| p.text.iter().find_map(Block::as_para).map(|t| t.text.to_string()).filter(|t| !t.is_empty());
    parts.iter().filter_map(|p| Some((text(p)?, (p.rect[0] + p.rect[2] / 2.0) * 400.0, (p.rect[1] + p.rect[3] / 2.0) * 200.0))).collect()
}

/// Where `value` is on the axis, by the labels of zero and `top`.
fn level(texts: &[(String, f32, f32)], [zero, top]: [&str; 2], value: f32) -> f32 {
    let y = |s: &str| texts.iter().find(|t| t.0 == s).unwrap_or_else(|| panic!("{s} in {texts:?}")).2;
    y(zero) + (y(top) - y(zero)) * value
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 1.0
}

#[test]
fn stacked_areas_fill_their_band_and_name_it_in_the_middle() {
    let t = texts(&chart("areaChart", "percentStacked", [[Some(21), Some(22), Some(23)], [Some(63), Some(66), Some(69)]], "zero"));
    let at = |s: &str| t.iter().find(|t| t.0 == s).unwrap();
    // Every 10%, and a quarter of each category is the first series'.
    assert!(t.iter().any(|t| t.0 == "90%"));
    let axis = ["0%", "100%"];
    assert!(near(at("22").2, level(&t, axis, 0.125)) && near(at("66").2, level(&t, axis, 0.625)), "{t:?}");
    // The names of the categories at the edges stay in the chart.
    let half = (400.0 - at("Name 2").1).min(at("Name 0").1);
    assert!(half > 14.0, "{t:?}");
}

#[test]
fn negative_shares_count_down_from_the_series_before() {
    let t = texts(&chart("areaChart", "percentStacked", [[Some(30), Some(-20), Some(10)], [Some(10), Some(-60), Some(-30)]], "zero"));
    assert!(t.iter().any(|t| t.0 == "-100%"), "{t:?}");
    // From 25% up down to 50% under zero.
    let y = t.iter().find(|t| t.0 == "-30").unwrap().2;
    assert!(near(y, level(&t, ["0%", "100%"], (0.25 - 0.5) / 2.0)), "{t:?}");
}

#[test]
fn stacked_lines_have_the_sums_on_the_axis_and_labels_at_the_right() {
    let t = texts(&chart("lineChart", "stacked", [[Some(31), Some(32), Some(33)], [Some(41), Some(42), Some(43)]], "zero"));
    let y = t.iter().find(|t| t.0 == "42").unwrap().2;
    assert!(near(y, level(&t, ["0", "80"], 74.0 / 80.0)), "{t:?}");
}

#[test]
fn blanks_are_zeros_or_gaps() {
    let zeros = |kind, grouping, blanks| {
        let p = chart(kind, grouping, [[Some(30), None, Some(33)], [Some(41), Some(42), Some(43)]], blanks);
        // The axis has a zero too.
        let zeros = texts(&p).iter().filter(|t| t.0 == "0").count() - 1;
        let runs = p.iter().filter_map(|p| match &p.geom { Geom::Paths(g) => Some(g[0].2.matches('M').count()), _ => None }).max().unwrap();
        (zeros, runs)
    };
    assert_eq!(zeros("lineChart", "standard", "zero"), (1, 1));
    assert_eq!(zeros("lineChart", "standard", "gap"), (0, 2));
    assert_eq!(zeros("lineChart", "standard", "span"), (0, 1));
    assert_eq!(zeros("lineChart", "stacked", "gap"), (1, 1));
    assert_eq!(zeros("areaChart", "standard", "gap"), (0, 1));
    assert_eq!(zeros("areaChart", "standard", "span"), (1, 1));
}
