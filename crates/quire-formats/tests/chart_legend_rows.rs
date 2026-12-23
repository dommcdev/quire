//! A legend above or below the plot whose entries don't fit in nine tenths of the chart's width goes
//! in rows of even columns, and those past half its height aren't shown (measured in Word, in points).
use std::io::{Cursor, Write};

use quire_model::{Inline, ShapePart, Story};

const C: &str = r#"xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships""#;

fn parts(names: &[&str], pos: &str, title: &str) -> Vec<ShapePart> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let mut add = |name: &str, xml: String| {
        zip.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(xml.as_bytes()).unwrap();
    };
    let cats: String = names.iter().enumerate().map(|(i, n)| format!(r#"<c:pt idx="{i}"><c:v>{n}</c:v></c:pt>"#)).collect();
    let vals: String = (0..names.len()).map(|i| format!(r#"<c:pt idx="{i}"><c:v>2</c:v></c:pt>"#)).collect();
    let n = names.len();
    add("word/document.xml", format!(r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" {C}><w:body><w:p><w:r><w:drawing><wp:inline><wp:extent cx="3810000" cy="2540000"/><wp:docPr id="1" name="c"/><a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/chart"><c:chart r:id="c"/></a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p></w:body></w:document>"#));
    add("word/_rels/document.xml.rels", r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="c" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/chart" Target="charts/chart1.xml"/></Relationships>"#.into());
    add(
        "word/charts/chart1.xml",
        format!(r#"<c:chartSpace {C}><c:chart>{title}<c:plotArea><c:layout/><c:pieChart><c:varyColors val="1"/><c:ser><c:idx val="0"/><c:order val="0"/><c:cat><c:strLit><c:ptCount val="{n}"/>{cats}</c:strLit></c:cat><c:val><c:numLit><c:ptCount val="{n}"/>{vals}</c:numLit></c:val></c:ser></c:pieChart></c:plotArea><c:legend><c:legendPos val="{pos}"/><c:overlay val="0"/><c:txPr><a:bodyPr/><a:p><a:pPr><a:defRPr sz="900" b="0"/></a:pPr></a:p></c:txPr></c:legend></c:chart></c:chartSpace>"#),
    );
    let doc = quire_formats::open(&zip.finish().unwrap().into_inner(), "a.docx").unwrap();
    let p = doc.para(Story::Body, &[0]).unwrap();
    let Some(Inline::Shape(d)) = p.objects.first() else { panic!("a chart, not {:?}", p.objects) };
    d.parts.clone()
}

/// Where the text of each part starts, those of a legend.
fn places(parts: &[ShapePart], names: &[&str]) -> Vec<[f32; 2]> {
    let find = |n: &&str| parts.iter().find(|p| p.text.iter().any(|b| b.as_para().is_some_and(|p| p.text == *n)));
    names.iter().filter_map(find).map(|p| [p.rect[0] * 300.0, p.rect[1] * 200.0]).collect()
}

/// How many names there are in each row.
fn rows(at: &[[f32; 2]]) -> Vec<usize> {
    at.chunk_by(|a, b| a[1] == b[1]).map(<[_]>::len).collect()
}

const NAMES: [&str; 6] = ["Nammmmmm", "Nbmmmmmm", "Ncmmmmmm", "Ndmmmmmm", "Nemmmmmm", "Nfmmmmmm"];

#[test]
fn rows_of_a_legend() {
    let names = NAMES;
    let below = places(&parts(&names, "b", ""), &names);
    assert_eq!(rows(&below), [3, 3]);
    for (a, b) in below.iter().zip(&below[3..]) {
        assert_eq!(a[0], b[0], "under each other");
        assert!((b[1] - a[1] - 16.9).abs() < 0.5, "{}", b[1] - a[1]);
    }
    assert!((below[1][0] - below[0][0] - (below[2][0] - below[1][0])).abs() < 0.01);
    // The last row is where the only one would be, and above the plot it's the first.
    let one = places(&parts(&names[..2], "b", ""), &names[..2]);
    assert_eq!(rows(&one), [2]);
    assert!((below[3][1] - one[0][1] - 1.5).abs() < 0.01);
    let above = places(&parts(&names, "t", ""), &names);
    assert_eq!(rows(&above), [3, 3]);
    assert!(above[0][1] < 12.0);
}

#[test]
fn too_many_rows() {
    let names: Vec<String> = (10..70).map(|i| format!("N{i}mmmmmm")).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    assert_eq!(rows(&places(&parts(&names, "b", ""), &names)), [3; 6]);
}

#[test]
fn title_of_an_unnamed_series() {
    let title = r#"<c:title><c:overlay val="0"/></c:title>"#;
    assert_eq!(places(&parts(&NAMES, "b", title), &["Chart Title"]).len(), 1);
}
