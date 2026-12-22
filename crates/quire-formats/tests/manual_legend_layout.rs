use quire_model::{Geom, Inline, ShapePart, Story};
use std::io::{Cursor, Write};

fn open_chart_parts(w_pt: f32, h_pt: f32, chart_xml: &str) -> Vec<ShapePart> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let rel = "http://purl.oclc.org/ooxml/officeDocument/relationships";
    let cx = (w_pt * 12_700.0).round() as i64;
    let cy = (h_pt * 12_700.0).round() as i64;
    for (name, xml) in [
        (
            "[Content_Types].xml",
            r#"<Types><Default Extension="xml" ContentType="application/xml"/></Types>"#.into(),
        ),
        (
            "_rels/.rels",
            format!(
                r#"<Relationships><Relationship Id="doc" Type="{rel}/officeDocument" Target="word/document.xml"/></Relationships>"#
            ),
        ),
        (
            "word/_rels/document.xml.rels",
            format!(
                r#"<Relationships><Relationship Id="chart" Type="{rel}/chart" Target="charts/chart1.xml"/></Relationships>"#
            ),
        ),
        (
            "word/document.xml",
            format!(
                r#"<w:document><w:body><w:p><w:r><w:drawing><wp:inline>
                <wp:extent cx="{cx}" cy="{cy}"/>
                <a:graphic><a:graphicData><c:chart r:id="chart"/></a:graphicData></a:graphic>
                </wp:inline></w:drawing></w:r></w:p></w:body></w:document>"#
            ),
        ),
        ("word/charts/chart1.xml", chart_xml.to_owned()),
    ] {
        zip.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(xml.as_bytes()).unwrap();
    }
    let bytes = zip.finish().unwrap().into_inner();
    let doc = quire_formats::open(&bytes, "manual_legend.docx").unwrap();
    let p = doc.para(Story::Body, &[0]).unwrap();
    let Inline::Shape(chart) = &p.objects[0] else {
        panic!("expected chart");
    };
    chart.parts.clone()
}

fn bar_chart_with_legend(legend_xml: &str, names: &[&str]) -> String {
    let series: String = names
        .iter()
        .enumerate()
        .map(|(i, name)| {
            format!(
                r#"<c:ser><c:idx val="{i}"/><c:order val="{i}"/>
                <c:tx><c:strRef><c:strCache><c:pt idx="0"><c:v>{name}</c:v></c:pt></c:strCache></c:strRef></c:tx>
                <c:cat><c:strRef><c:strCache><c:pt idx="0"><c:v>Q1</c:v></c:pt><c:pt idx="1"><c:v>Q2</c:v></c:pt></c:strCache></c:strRef></c:cat>
                <c:val><c:numRef><c:numCache><c:pt idx="0"><c:v>4</c:v></c:pt><c:pt idx="1"><c:v>2</c:v></c:pt></c:numCache></c:numRef></c:val>
                </c:ser>"#
            )
        })
        .collect();
    format!(
        r#"<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main">
        <c:chart><c:plotArea>
          <c:barChart><c:barDir val="col"/><c:grouping val="clustered"/>{series}</c:barChart>
          <c:catAx/><c:valAx><c:majorGridlines/></c:valAx>
        </c:plotArea>{legend_xml}</c:chart></c:chartSpace>"#
    )
}

fn max_gridline_x(parts: &[ShapePart]) -> f32 {
    parts
        .iter()
        .filter_map(|p| match &p.geom {
            Geom::Paths(ps) if p.line == Some(0xD9D9D9FF) => {
                ps[0].2.split_whitespace().nth(2)?.trim_start_matches('L').parse::<f32>().ok()
            }
            _ => None,
        })
        .fold(0.0f32, f32::max)
}

#[test]
fn manual_legend_reserves_plot_space_when_not_overlay_and_spaces_entries_evenly() {
    let (w, h) = (432.0, 252.0);

    // 1. Horizontal full-width manual legend with legendPos="r" and overlay="0":
    //    Word still reserves space on the right for the legend (~69 pt gap on 432 pt chart)
    //    and distributes the three entries evenly across the manual box width.
    let horiz = open_chart_parts(
        w,
        h,
        &bar_chart_with_legend(
            r#"<c:legend><c:legendPos val="r"/><c:overlay val="0"/><c:layout><c:manualLayout>
            <c:xMode val="edge"/><c:yMode val="edge"/><c:x val="0"/><c:y val="0.12"/><c:w val="1"/><c:h val="0.20"/>
            </c:manualLayout></c:layout></c:legend>"#,
            &["1. series", "2. series", "3. series"],
        ),
    );
    let right_x = max_gridline_x(&horiz);
    assert!(
        (w - right_x - 69.0).abs() < 6.0,
        "expected ~69 pt right legend gap on 432 pt chart, got {}",
        w - right_x
    );
    let xs: Vec<f32> = ["1. series", "2. series", "3. series"]
        .iter()
        .map(|name| {
            horiz
                .iter()
                .find(|p| p.text.iter().any(|b| b.as_para().is_some_and(|para| para.text.as_str() == *name)))
                .unwrap()
                .rect[0]
                * w
        })
        .collect();
    let pitch1 = xs[1] - xs[0];
    let pitch2 = xs[2] - xs[1];
    assert!((pitch1 - pitch2).abs() < 1.0 && pitch1 > 100.0, "entries spaced evenly: {xs:?}");

    // 2. When overlay="1", Word does NOT reserve right-side plot space.
    let overlaid = open_chart_parts(
        w,
        h,
        &bar_chart_with_legend(
            r#"<c:legend><c:legendPos val="r"/><c:overlay val="1"/><c:layout><c:manualLayout>
            <c:xMode val="edge"/><c:yMode val="edge"/><c:x val="0.70"/><c:y val="0.45"/><c:w val="0.28"/><c:h val="0.20"/>
            </c:manualLayout></c:layout></c:legend>"#,
            &["1. series", "2. series", "3. series"],
        ),
    );
    assert!(max_gridline_x(&overlaid) > right_x + 40.0, "overlay=1 should not shrink plot width");

    // 3. Vertical manual legend distributes entries evenly across its height (h / n per slot).
    let vert = open_chart_parts(
        w,
        h,
        &bar_chart_with_legend(
            r#"<c:legend><c:legendPos val="r"/><c:overlay val="0"/><c:layout><c:manualLayout>
            <c:xMode val="edge"/><c:yMode val="edge"/><c:x val="0.72"/><c:y val="0.44"/><c:w val="0.26"/><c:h val="0.45"/>
            </c:manualLayout></c:layout></c:legend>"#,
            &["First entry name", "Second entry name", "Third entry name"],
        ),
    );
    let ys: Vec<f32> = ["First entry name", "Second entry name", "Third entry name"]
        .iter()
        .map(|name| {
            vert.iter()
                .find(|p| p.text.iter().any(|b| b.as_para().is_some_and(|para| para.text.as_str() == *name)))
                .unwrap()
                .rect[1]
                * h
        })
        .collect();
    let expected_slot = 0.45 * h / 3.0; // 37.8 pt
    assert!(((ys[1] - ys[0]) - expected_slot).abs() < 0.5, "vertical pitch {} != {expected_slot}", ys[1] - ys[0]);
    assert!(((ys[2] - ys[1]) - expected_slot).abs() < 0.5, "vertical pitch {} != {expected_slot}", ys[2] - ys[1]);
}
