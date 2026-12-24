//! Surface charts and the letter spacing of a chart's title (measured in Word).

use quire_model::{Block, Geom, Inline, ShapePart, Story};
use std::io::{Cursor, Write};

const W: f32 = 300.0;
const H: f32 = 200.0;

/// The parts of a chart of a document with a theme.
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

const ROWS: [&[f32]; 3] = [&[4.3, 2.5, 3.5, 4.5], &[2.4, 4.4, 1.8, 2.8], &[2.0, 2.0, 3.0, 5.0]];

/// A surface over `rows`, turned by `x` and `y`.
fn surface(rows: &[&[f32]], [x, y, wide]: [u32; 3], group: &str, own: &str) -> Vec<ShapePart> {
    let points = |v: Vec<String>| v.iter().enumerate().map(|(i, v)| format!(r#"<c:pt idx="{i}"><c:v>{v}</c:v></c:pt>"#)).collect::<String>();
    let sers: String = rows
        .iter()
        .enumerate()
        .map(|(i, r)| {
            let (cats, vals) = (points((1..=r.len()).map(|k| format!("K{k}")).collect()), points(r.iter().map(|v| v.to_string()).collect()));
            format!(r#"<c:ser><c:tx><c:v>S{}</c:v></c:tx><c:cat><c:strRef><c:strCache>{cats}</c:strCache></c:strRef></c:cat><c:val><c:numRef><c:numCache>{vals}</c:numCache></c:numRef></c:val></c:ser>"#, i + 1)
        })
        .collect();
    let axis = |tag: &str, more: &str| format!(r#"<c:{tag}>{more}<c:majorTickMark val="out"/><c:minorTickMark val="none"/></c:{tag}>"#);
    parts(&format!(
        r#"<c:style val="2"/><c:chart><c:view3D><c:rotX val="{x}"/><c:rotY val="{y}"/><c:rAngAx val="0"/><c:perspective val="{wide}"/></c:view3D><c:plotArea><c:{group}>{own}{sers}</c:{group}>{}{}{}</c:plotArea><c:legend><c:legendPos val="r"/><c:overlay val="0"/></c:legend></c:chart><c:txPr><a:bodyPr/><a:p><a:pPr><a:defRPr sz="1000"><a:latin typeface="Calibri"/></a:defRPr></a:pPr></a:p></c:txPr>"#,
        axis("catAx", ""),
        axis("valAx", "<c:majorGridlines/>"),
        axis("serAx", ""),
    ))
}

fn named(parts: &[ShapePart]) -> Vec<(String, f32, f32)> {
    let text = |p: &ShapePart| Some((p.text.first()?.as_para()?.text.to_string(), (p.rect[0] + p.rect[2] / 2.0) * W, (p.rect[1] + p.rect[3] / 2.0) * H));
    parts.iter().filter_map(text).collect()
}

fn place(parts: &[ShapePart], name: &str) -> [f32; 2] {
    let (_, x, y) = named(parts).into_iter().find(|t| t.0 == name).unwrap_or_else(|| panic!("no {name}"));
    [x, y]
}

/// The filled pieces of the sheet: their corners and colours.
fn pieces(parts: &[ShapePart]) -> Vec<(Vec<[f32; 2]>, u32)> {
    let corners = |d: &str| {
        let at: Vec<f32> = d.split(|c: char| c.is_whitespace() || c.is_alphabetic()).filter_map(|v| v.parse().ok()).collect();
        at.chunks(2).map(|p| [p[0], p[1]]).collect()
    };
    parts
        .iter()
        .filter_map(|p| match (&p.geom, p.fill) {
            (Geom::Paths(paths), Some(fill)) => Some((corners(&paths[0].2), fill)),
            _ => None,
        })
        .collect()
}

fn close(a: [f32; 2], b: [f32; 2]) {
    assert!((a[0] - b[0]).abs() < 1.2 && (a[1] - b[1]).abs() < 1.2, "{a:?} instead of {b:?}");
}

#[test]
fn a_surface_is_seen_by_an_eye() {
    let all = surface(&ROWS, [15, 20, 30], "surface3DChart", "");
    for (name, x, y) in [("K1", 28.6, 152.9), ("K4", 205.8, 175.6), ("S1", 219.8, 162.6), ("S3", 244.4, 120.2), ("0", 16.7, 139.9), ("5", 12.2, 40.3)] {
        close(place(&all, name), [x, y]);
    }
    // Its first and last corners.
    let on: Vec<[f32; 2]> = pieces(&all).into_iter().flat_map(|p| p.0).collect();
    for corner in [[24.7, 54.8], [238.7, 29.5]] {
        assert!(on.iter().any(|p| (p[0] - corner[0]).abs() < 2.0 && (p[1] - corner[1]).abs() < 2.0), "no {corner:?}");
    }
}

#[test]
fn its_legend_has_its_heights() {
    let names = |parts: &[ShapePart]| named(parts).into_iter().map(|t| t.0).filter(|t| t.contains('-')).collect::<Vec<_>>();
    assert_eq!(names(&surface(&ROWS, [15, 20, 30], "surface3DChart", "")), ["4-5", "3-4", "2-3", "1-2", "0-1"]);
    // Leaning forwards, there's less room for values.
    assert_eq!(names(&surface(&ROWS, [45, 20, 30], "surface3DChart", "")), ["4-6", "2-4", "0-2"]);
}

/// A sheet seen from right above.
fn above(rows: &[&[f32]]) -> Vec<(Vec<[f32; 2]>, u32)> {
    pieces(&surface(rows, [90, 0, 0], "surface3DChart", ""))
}

#[test]
fn a_cell_is_folded_where_that_is_highest() {
    // Whether a height's line bends in the middle, on the fold.
    let bends = |rows: &[&[f32]]| {
        let on: Vec<[f32; 2]> = above(rows).into_iter().flat_map(|p| p.0).collect();
        let middle = [0, 1].map(|k| {
            let (low, high) = on.iter().fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(p[k]), b.max(p[k])));
            (low + high) / 2.0
        });
        on.iter().any(|p| (p[0] - middle[0]).abs() < 0.5 && (p[1] - middle[1]).abs() < 0.5)
    };
    assert!(bends(&[&[0.0, 0.0], &[0.0, 4.0]]));
    assert!(bends(&[&[0.0, 4.0], &[0.0, 0.0]]));
    // Here the fold is as high as it gets.
    assert!(!bends(&[&[4.0, 0.0], &[0.0, 4.0]]));
    assert!(!bends(&[&[0.0, 4.0], &[4.0, 0.0]]));
}

#[test]
fn light_falls_on_it_from_the_upper_right() {
    let light = |rows: &[&[f32]]| above(rows)[0].1 >> 8 & 0xFF;
    let (left, right) = (light(&[&[0.0, 1.0], &[0.0, 1.0]]), light(&[&[1.0, 0.0], &[1.0, 0.0]]));
    assert!(right > left + 60, "{left} and {right}");
}

#[test]
fn wireframes_are_only_lines() {
    let all = surface(&ROWS, [15, 20, 30], "surface3DChart", r#"<c:wireframe val="1"/>"#);
    assert!(pieces(&all).is_empty());
    // Of the pieces and of the keys in the legend.
    let keys = named(&all).into_iter().filter(|t| t.0.contains('-')).count();
    assert_eq!(keys, 5);
    assert!(all.iter().filter(|p| matches!(p.geom, Geom::Paths(_)) && p.line.is_some()).count() > 40);
}

#[test]
fn a_surface_without_values_draws_nothing_wrong() {
    for rows in [&[&[][..]][..], &[&[1.0][..]], &[&[1.0, 1.0], &[1.0, 1.0]], &[&[0.0, 0.0], &[0.0, 0.0]]] {
        for group in ["surfaceChart", "surface3DChart"] {
            let all = surface(rows, [15, 20, 30], group, "");
            assert!(all.iter().all(|p| p.rect.iter().all(|v| v.is_finite())));
        }
    }
}

#[test]
fn a_title_has_its_letter_spacing() {
    let all = parts(r#"<c:chart><c:title><c:tx><c:rich><a:bodyPr/><a:p><a:pPr><a:defRPr/></a:pPr><a:r><a:rPr spc="99"/><a:t>Title</a:t></a:r></a:p></c:rich></c:tx></c:title><c:plotArea><c:barChart><c:ser><c:val><c:numRef><c:numCache><c:pt idx="0"><c:v>1</c:v></c:pt></c:numCache></c:numRef></c:val></c:ser></c:barChart><c:catAx/><c:valAx/></c:plotArea></c:chart>"#);
    let title = all.iter().flat_map(|p| &p.text).filter_map(Block::as_para).find(|p| p.text.to_string() == "Title").unwrap();
    assert_eq!(title.runs[0].props.spacing, Some(20));
}
