//! How many intervals an automatic value axis has: that depends on the chart's height without its
//! title and legend and on the labels' size, not on the plot's. Measured in Word.
use std::io::{Cursor, Write};

use quire_model::{Block, Inline, Story};

const C: &str = r#"xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships""#;

/// The texts of a chart `w`×`h` points large, with `head` before its plot area holding `plot`.
fn labels(w: u32, h: u32, head: &str, plot: &str) -> Vec<String> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opt = zip::write::SimpleFileOptions::default();
    let mut add = |name: &str, xml: String| {
        zip.start_file(name, opt).unwrap();
        zip.write_all(xml.as_bytes()).unwrap();
    };
    add("word/document.xml", format!(r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" {C}><w:body><w:p><w:r><w:drawing><wp:inline><wp:extent cx="{}" cy="{}"/><wp:docPr id="1" name="c"/><a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/chart"><c:chart r:id="c"/></a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p></w:body></w:document>"#, w * 12700, h * 12700));
    add("word/_rels/document.xml.rels", r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="c" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/chart" Target="charts/chart1.xml"/></Relationships>"#.into());
    add("word/charts/chart1.xml", format!("<c:chartSpace {C}><c:chart>{head}<c:plotArea>{plot}</c:plotArea></c:chart></c:chartSpace>"));
    let doc = quire_formats::open(&zip.finish().unwrap().into_inner(), "a.docx").unwrap();
    let Inline::Shape(sh) = &doc.para(Story::Body, &[0]).unwrap().objects[0] else { panic!("expected a chart") };
    sh.parts.iter().flat_map(|p| p.text.iter().filter_map(Block::as_para)).map(|p| p.text.to_string()).filter(|t| !t.is_empty()).collect()
}

fn axis(id: u32, size: u32, deleted: bool) -> String {
    format!(r#"<c:valAx><c:axId val="{id}"/><c:delete val="{}"/><c:txPr><a:p><a:pPr><a:defRPr sz="{}"/></a:pPr></a:p></c:txPr></c:valAx>"#, deleted as u8, size * 100)
}

fn group(kind: &str, dir: &str, value: f64, id: u32) -> String {
    format!(r#"<c:{kind}>{dir}<c:ser><c:idx val="0"/><c:val><c:numLit><c:ptCount val="1"/><c:pt idx="0"><c:v>{value}</c:v></c:pt></c:numLit></c:val></c:ser><c:axId val="9"/><c:axId val="{id}"/></c:{kind}>"#)
}

const CATS: &str = r#"<c:catAx><c:axId val="9"/><c:delete val="1"/></c:catAx>"#;

fn column(h: u32, size: u32, head: &str) -> usize {
    labels(200, h, head, &format!("{}{CATS}{}", group("barChart", r#"<c:barDir val="col"/>"#, 4.3, 1), axis(1, size, false))).iter().filter(|t| t.parse::<f64>().is_ok()).count() - 1
}

#[test]
fn intervals_follow_the_charts_height_and_the_labels_size() {
    assert_eq!([76, 78, 98, 100, 152, 154].map(|h| column(h, 9, "")), [1, 3, 3, 5, 5, 10]);
    assert_eq!([166, 172, 226, 232, 370, 376].map(|h| column(h, 24, "")), [1, 3, 3, 5, 5, 10]);
    let title = r#"<c:title><c:tx><c:rich><a:p><a:r><a:rPr sz="1800"/><a:t>Title</a:t></a:r></a:p></c:rich></c:tx></c:title>"#;
    assert_eq!([106, 109, 127, 130, 181, 184].map(|h| column(h, 9, title)), [1, 3, 3, 5, 5, 10]);
}

#[test]
fn intervals_of_a_horizontal_axis_follow_the_charts_width() {
    let bars = |w: u32| labels(w, 150, "", &format!("{}{CATS}{}", group("barChart", r#"<c:barDir val="bar"/>"#, 4.3, 1), axis(1, 9, false))).iter().filter(|t| t.parse::<f64>().is_ok()).count() - 1;
    assert_eq!([129, 132, 201, 204, 380, 386].map(bars), [1, 3, 3, 5, 5, 10]);
}

#[test]
fn lines_on_a_deleted_secondary_axis_use_the_columns_axis() {
    let chart = |deleted| labels(300, 200, "", &format!("{}{}{CATS}{}{}", group("barChart", r#"<c:barDir val="col"/>"#, 8.0, 1), group("lineChart", "", 30.25, 2), axis(1, 9, false), axis(2, 9, deleted)));
    assert!(chart(true).contains(&"35".to_string()) && !chart(true).contains(&"8".to_string()), "{:?}", chart(true));
    assert!(chart(false).contains(&"35".to_string()) && chart(false).contains(&"8".to_string()), "{:?}", chart(false));
}
