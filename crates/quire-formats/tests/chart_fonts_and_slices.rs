//! The fonts of a chart's text, colours that vary by point, and pulled out slices (measured in Word).

use quire_model::{Block, FontRef, Geom, Inline, ShapePart, Story};
use std::io::{Cursor, Write};

const W: f32 = 304.45;
const H: f32 = 171.2;

/// The parts of a chart of a document whose theme has Georgia and Verdana.
fn parts(chart: &str) -> Vec<ShapePart> {
    let chart = format!(r#"<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main">{chart}</c:chartSpace>"#);
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let rel = "http://purl.oclc.org/ooxml/officeDocument/relationships";
    let (cx, cy) = ((W * 12_700.0) as i64, (H * 12_700.0) as i64);
    for (name, xml) in [
        ("[Content_Types].xml", r#"<Types><Default Extension="xml" ContentType="application/xml"/></Types>"#.into()),
        ("_rels/.rels", format!(r#"<Relationships><Relationship Id="doc" Type="{rel}/officeDocument" Target="word/document.xml"/></Relationships>"#)),
        ("word/_rels/document.xml.rels", format!(r#"<Relationships><Relationship Id="chart" Type="{rel}/chart" Target="charts/chart1.xml"/><Relationship Id="theme" Type="{rel}/theme" Target="theme/theme1.xml"/></Relationships>"#)),
        ("word/theme/theme1.xml", r#"<a:theme><a:themeElements><a:fontScheme><a:majorFont><a:latin typeface="Verdana"/></a:majorFont><a:minorFont><a:latin typeface="Georgia"/></a:minorFont></a:fontScheme><a:fmtScheme><a:lnStyleLst><a:ln w="9525"/></a:lnStyleLst></a:fmtScheme></a:themeElements></a:theme>"#.into()),
        (
            "word/document.xml",
            format!(r#"<w:document><w:body><w:p><w:r><w:drawing><wp:inline><wp:extent cx="{cx}" cy="{cy}"/><a:graphic><a:graphicData><c:chart r:id="chart"/></a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p></w:body></w:document>"#),
        ),
        ("word/charts/chart1.xml", chart),
    ] {
        zip.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(xml.as_bytes()).unwrap();
    }
    let doc = quire_formats::open(&zip.finish().unwrap().into_inner(), "chart.docx").unwrap();
    let Inline::Shape(chart) = &doc.para(Story::Body, &[0]).unwrap().objects[0] else { panic!("no chart") };
    chart.parts.clone()
}

/// The font, size in half points and bold of a chart's text.
fn text(parts: &[ShapePart], text: &str) -> (String, u16, bool) {
    let p = parts.iter().flat_map(|p| &p.text).filter_map(Block::as_para).find(|p| p.text.to_string() == text).unwrap_or_else(|| panic!("no {text}"));
    let props = &p.runs[0].props;
    let Some(FontRef::Name(font)) = &props.fonts.ascii else { panic!("no font") };
    (font.to_string(), props.size.unwrap(), props.bold == Some(true))
}

fn series(own: &str) -> String {
    let points = |v: [&str; 3]| (0..3).map(|i| format!(r#"<c:pt idx="{i}"><c:v>{}</c:v></c:pt>"#, v[i])).collect::<String>();
    format!(
        r#"<c:ser><c:tx><c:v>Name</c:v></c:tx>{own}<c:cat><c:strRef><c:strCache>{}</c:strCache></c:strRef></c:cat><c:val><c:numRef><c:numCache>{}</c:numCache></c:numRef></c:val></c:ser>"#,
        points(["K1", "K2", "K3"]),
        points(["2", "1", "1"])
    )
}

const LEGEND: &str = r#"<c:legend><c:legendPos val="r"/><c:overlay val="0"/></c:legend>"#;

fn latin(font: &str, size: u32) -> String {
    format!(r#"<c:txPr><a:bodyPr/><a:p><a:pPr><a:defRPr sz="{size}"><a:latin typeface="{font}"/></a:defRPr></a:pPr></a:p></c:txPr>"#)
}

fn columns(title: &str, inner: &str, whole: &str) -> String {
    format!(r#"<c:chart>{title}<c:plotArea><c:barChart>{inner}</c:barChart><c:catAx/><c:valAx/></c:plotArea>{LEGEND}</c:chart>{whole}"#)
}

#[test]
fn text_has_the_fonts_of_the_chart_and_the_theme() {
    let two = series("") + &series("");
    assert_eq!(text(&parts(&columns("", &two, "")), "K1"), ("Georgia".into(), 20, false));
    let title = |props: &str| format!(r#"<c:title><c:tx><c:rich><a:bodyPr/><a:p>{props}<a:r><a:t>Title</a:t></a:r></a:p></c:rich></c:tx></c:title>"#);
    let all = parts(&columns(&title("<a:pPr><a:defRPr/></a:pPr>"), &two, &latin("Tahoma", 1000)));
    assert_eq!(text(&all, "K1"), ("Tahoma".into(), 20, false));
    assert_eq!(text(&all, "Name"), ("Tahoma".into(), 20, false));
    assert_eq!(text(&all, "Title"), ("Tahoma".into(), 24, true));
    // A title whose paragraph has no text properties has nothing from the chart.
    let all = parts(&columns(&title(""), &two, &latin("Tahoma", 1000)));
    assert_eq!(text(&all, "Title"), ("Arial".into(), 36, false));
    assert_eq!(text(&parts(&columns("", &two, &latin("+mj-lt", 900))), "K1"), ("Verdana".into(), 18, false));
}

#[test]
fn the_columns_of_a_single_series_vary_unless_it_says_not() {
    let shown = |inner: &str| {
        let all = parts(&columns("", inner, ""));
        let mut fills: Vec<u32> = all.iter().filter(|p| matches!(p.geom, Geom::Preset(..)) && p.rect[3] > 0.2 && p.rect[2] < 0.9).filter_map(|p| p.fill).collect();
        fills.dedup();
        (fills.len(), all.iter().flat_map(|p| &p.text).filter_map(Block::as_para).filter(|p| p.text.to_string() == "Name").count())
    };
    assert_eq!(shown(&series("")), (3, 0));
    assert_eq!(shown(&format!(r#"<c:varyColors val="0"/>{}"#, series(""))), (1, 1));
}

/// The left, top and width of each slice, in points.
fn slices(own: &str) -> Vec<[f32; 3]> {
    let all = parts(&format!(r#"<c:chart><c:autoTitleDeleted val="1"/><c:plotArea><c:pieChart><c:varyColors val="1"/>{}</c:pieChart></c:plotArea></c:chart>"#, series(own)));
    let slices = all.iter().filter(|p| matches!(p.geom, Geom::Paths(..)) && p.fill.is_some());
    slices
        .map(|p| {
            assert_eq!(p.line, None, "slices have no lines of their own");
            let Geom::Paths(paths) = &p.geom else { unreachable!() };
            let n: Vec<f32> = paths[0].2.split(|c: char| !c.is_ascii_digit() && c != '.' && c != '-').filter_map(|n| n.parse().ok()).collect();
            let ends = |at: usize| n.iter().skip(at).step_by(2).fold((f32::MAX, f32::MIN), |(a, b), v| (a.min(*v), b.max(*v)));
            let ((x0, x1), (y0, _)) = (ends(0), ends(1));
            [x0, y0, x1 - x0]
        })
        .collect()
}

fn close(got: [f32; 3], expected: [f32; 3]) {
    assert!(got.iter().zip(expected).all(|(a, b)| (a - b).abs() < 0.6), "{got:?}, not {expected:?}");
}

#[test]
fn slices_are_pulled_out_within_the_chart() {
    // (The first is half the pie, the others are quarters.)
    let (x, y, r) = (W / 2.0, H / 2.0, 74.6);
    close(slices("")[0], [x, y - r, r]);
    let all = slices(r#"<c:explosion val="25"/>"#);
    let less = r / 1.25;
    close(all[0], [x + less * 0.25, y - less, less]);
    let by = less * 0.25 * 0.707;
    close(all[1], [x - less - by, y + by, less]);
    // One by itself doesn't make the pie smaller, and stays inside.
    let one = |by: u32| slices(&format!(r#"<c:dPt><c:idx val="1"/><c:explosion val="{by}"/></c:dPt>"#));
    close(one(10)[0], [x, y - r, r]);
    close(one(10)[1], [x - r - r * 0.0707, y + r * 0.0707, r]);
    close(one(80)[1], [x - r - 10.6, y + 10.6, r]);
}

#[test]
fn labels_left_out_are_shown_and_take_room() {
    let flags = |names: &[&str]| format!("<c:dLbls>{}</c:dLbls>", names.iter().map(|n| format!(r#"<c:show{n} val="0"/>"#)).collect::<String>());
    let radius = |own: String| slices(&own)[0][2];
    let all = ["LegendKey", "Val", "CatName", "SerName", "Percent", "BubbleSize"];
    assert!((radius(flags(&all)) - 74.6).abs() < 0.3);
    // The size of bubbles counts, though a pie has none to show.
    assert!((radius(flags(&all[..5])) - 63.9).abs() < 0.3);
    assert!((radius(flags(&all[1..])) - 74.6).abs() < 0.3);
}
