//! Bars have the outlines of their series, in its width and dashes, cut off at the plot; so have the
//! legend's keys, up to a width. Each series is drawn over the one before. Bars below zero are white
//! unless `c:invertIfNegative` is off. Measured in Word.
use std::io::{Cursor, Write};

use quire_model::{Geom, Inline, LineDash, ShapePart, Story};

const C: &str = r#"xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships""#;

/// The filled or outlined boxes of a chart 360×200 points large, its text at 9 points.
fn boxes(plot: &str) -> Vec<ShapePart> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opt = zip::write::SimpleFileOptions::default();
    let mut add = |name: &str, xml: String| {
        zip.start_file(name, opt).unwrap();
        zip.write_all(xml.as_bytes()).unwrap();
    };
    add("word/document.xml", format!(r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" {C}><w:body><w:p><w:r><w:drawing><wp:inline><wp:extent cx="{}" cy="{}"/><wp:docPr id="1" name="c"/><a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/chart"><c:chart r:id="c"/></a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p></w:body></w:document>"#, 360 * 12700, 200 * 12700));
    add("word/_rels/document.xml.rels", r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="c" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/chart" Target="charts/chart1.xml"/></Relationships>"#.into());
    add("word/charts/chart1.xml", format!("<c:chartSpace {C}><c:chart><c:autoTitleDeleted val=\"1\"/><c:plotArea>{plot}</c:plotArea><c:legend><c:legendPos val=\"b\"/></c:legend></c:chart><c:txPr><a:p><a:pPr><a:defRPr sz=\"900\"/></a:pPr></a:p></c:txPr></c:chartSpace>"));
    let doc = quire_formats::open(&zip.finish().unwrap().into_inner(), "a.docx").unwrap();
    let Inline::Shape(sh) = &doc.para(Story::Body, &[0]).unwrap().objects[0] else { panic!("expected a chart") };
    // (The chart's own box isn't one, nor are its gridlines.)
    let bar = |p: &&ShapePart| p.text.is_empty() && p.effects.clip.is_some() || matches!(&p.geom, Geom::Preset(..)) && p.rect[3] < 0.05 && p.text.is_empty();
    sh.parts.iter().filter(bar).cloned().collect()
}

fn series(props: &str, invert: &str, values: [f64; 2]) -> String {
    let [a, b] = values;
    format!(r#"<c:ser><c:tx><c:v>S</c:v></c:tx><c:spPr>{props}</c:spPr>{invert}<c:val><c:numLit><c:ptCount val="2"/><c:pt idx="0"><c:v>{a}</c:v></c:pt><c:pt idx="1"><c:v>{b}</c:v></c:pt></c:numLit></c:val></c:ser>"#)
}

fn columns(series: &str) -> Vec<ShapePart> {
    boxes(&format!(r#"<c:barChart><c:barDir val="col"/><c:grouping val="clustered"/>{series}<c:axId val="1"/><c:axId val="2"/></c:barChart><c:catAx><c:axId val="1"/><c:delete val="1"/></c:catAx><c:valAx><c:axId val="2"/></c:valAx>"#))
}

const KEEP: &str = r#"<c:invertIfNegative val="0"/>"#;

fn line(width: f32, color: &str, dash: &str) -> String {
    format!(r#"<a:ln w="{}"><a:solidFill><a:srgbClr val="{color}"/></a:solidFill><a:prstDash val="{dash}"/></a:ln>"#, width * 12700.0)
}

#[test]
fn bars_and_legend_keys_are_outlined_like_their_series() {
    let red = format!("<a:noFill/>{}", line(6.0, "FF0000", "sysDot"));
    let green = format!(r#"<a:solidFill><a:srgbClr val="0000FF"/></a:solidFill>{}"#, line(1.5, "00FF00", "solid"));
    let parts = columns(&(series(&red, KEEP, [3.0, 4.0]) + &series(&green, KEEP, [2.0, 5.0])));
    let looks = |clipped: bool| parts.iter().filter(|p| p.effects.clip.is_some() == clipped && p.line.is_some()).map(|p| (p.fill, p.line.unwrap(), p.line_w, p.effects.line_dash)).collect::<Vec<_>>();
    let (one, two) = ((None, 0xFF0000FF, 6.0, LineDash::SysDot), (Some(0x0000FFFF), 0x00FF00FF, 1.5, LineDash::Solid));
    assert_eq!(looks(true), [one, one, two, two], "the bars, a series at a time");
    assert!(looks(false).contains(&two), "the second key: {:?}", looks(false));
}

#[test]
fn bars_below_zero_are_white_unless_told_otherwise() {
    let fills = |invert| {
        let parts = columns(&series(r#"<a:solidFill><a:srgbClr val="0000FF"/></a:solidFill><a:ln w="38100"><a:solidFill><a:srgbClr val="00FF00"/></a:solidFill></a:ln>"#, invert, [3.0, -2.0]));
        parts.iter().filter(|p| p.effects.clip.is_some()).map(|p| p.fill.unwrap()).collect::<Vec<_>>()
    };
    assert_eq!(fills(KEEP), [0x0000FFFF, 0x0000FFFF]);
    assert_eq!(fills(""), [0x0000FFFF, 0xFFFFFFFF]);
    let plain = columns(&series("", "", [3.0, -2.0]));
    let below: Vec<_> = plain.iter().filter(|p| p.effects.clip.is_some()).map(|p| (p.fill, p.line, p.line_w)).collect();
    assert_eq!(below, [(Some(0xFFFFFFFF), Some(0x000000FF), 0.75)]);
}

#[test]
fn a_legend_keys_outline_is_only_so_wide() {
    let parts = columns(&series(&line(6.0, "FF0000", "solid"), KEEP, [3.0, 4.0]));
    let key = parts.iter().find(|p| p.effects.clip.is_none() && p.line == Some(0xFF0000FF)).expect("a key");
    assert_eq!(key.line_w, 3.5);
}
