//! A chart title moved by hand wraps where it would at the top, in the middle of its box, stays
//! inside the chart, and leaves the plot as much room (measured in Word, in points).
use std::io::{Cursor, Write};

use quire_model::{Inline, ShapePart, Story};

const C: &str = r#"xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships""#;
const LONG: &str = "When opened in Writer the long chart title flows out of the chart area.";

fn parts(text: &str, at: Option<[f32; 2]>) -> Vec<ShapePart> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let mut add = |name: &str, xml: String| {
        zip.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(xml.as_bytes()).unwrap();
    };
    let layout = at.map_or(String::new(), |[x, y]| format!(r#"<c:layout><c:manualLayout><c:xMode val="edge"/><c:yMode val="edge"/><c:x val="{x}"/><c:y val="{y}"/></c:manualLayout></c:layout>"#));
    add("word/document.xml", format!(r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" {C}><w:body><w:p><w:r><w:drawing><wp:inline><wp:extent cx="5486400" cy="3200400"/><wp:docPr id="1" name="c"/><a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/chart"><c:chart r:id="c"/></a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p></w:body></w:document>"#));
    add("word/_rels/document.xml.rels", r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="c" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/chart" Target="charts/chart1.xml"/></Relationships>"#.into());
    add(
        "word/charts/chart1.xml",
        format!(r#"<c:chartSpace {C}><c:chart><c:title><c:tx><c:rich><a:bodyPr/><a:p><a:pPr><a:defRPr sz="1400" b="0"/></a:pPr><a:r><a:t>{text}</a:t></a:r></a:p></c:rich></c:tx>{layout}<c:overlay val="0"/></c:title><c:plotArea><c:barChart><c:barDir val="col"/><c:grouping val="clustered"/><c:ser><c:idx val="0"/><c:order val="0"/><c:val><c:numLit><c:ptCount val="1"/><c:pt idx="0"><c:v>4.3</c:v></c:pt></c:numLit></c:val></c:ser><c:axId val="9"/><c:axId val="1"/></c:barChart><c:catAx><c:axId val="9"/></c:catAx><c:valAx><c:axId val="1"/></c:valAx></c:plotArea></c:chart></c:chartSpace>"#),
    );
    let doc = quire_formats::open(&zip.finish().unwrap().into_inner(), "a.docx").unwrap();
    let p = doc.para(Story::Body, &[0]).unwrap();
    let Some(Inline::Shape(d)) = p.objects.first() else { panic!("a chart, not {:?}", p.objects) };
    d.parts.clone()
}

/// The middle and top of the part with this text.
fn place(parts: &[ShapePart], text: &str) -> [f32; 2] {
    let part = parts.iter().find(|p| p.text.iter().any(|b| b.as_para().is_some_and(|p| p.text == text))).unwrap_or_else(|| panic!("no {text}"));
    [(part.rect[0] + part.rect[2] / 2.0) * 432.0, part.rect[1] * 252.0]
}

#[test]
fn moved_titles() {
    let near = |a: f32, b: f32| assert!((a - b).abs() < 2.0, "{a} instead of {b}");
    for text in ["Short title", LONG] {
        let auto = parts(text, None);
        for at in [[0.0, 0.0], [0.4, 0.3], [0.9, 0.6]] {
            let moved = parts(text, Some(at));
            // The labels of the axis stay where they are.
            assert_eq!(place(&moved, "5"), place(&auto, "5"), "{text} {at:?}");
            assert!((place(&moved, text)[1] - at[1] * 252.0 - 1.5).abs() < 0.1);
        }
    }
    // From 46.1 to 102.9, and at the right edge from 372.3 to 429.1.
    near(place(&parts("Short title", Some([0.1, 0.0])), "Short title")[0], 74.5);
    near(place(&parts("Short title", Some([0.9, 0.0])), "Short title")[0], 400.7);
    // Its first line from 89.5 to 428.2, and from 93.5 to 432.2.
    near(place(&parts(LONG, Some([0.2, 0.0])), LONG)[0], 258.9);
    near(place(&parts(LONG, Some([0.8, 0.0])), LONG)[0], 262.4);
}
