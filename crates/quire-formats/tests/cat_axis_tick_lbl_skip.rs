use quire_model::{Inline, ShapePart, Story};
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
    let doc = quire_formats::open(&bytes, "tick_skip.docx").unwrap();
    let p = doc.para(Story::Body, &[0]).unwrap();
    let Inline::Shape(chart) = &p.objects[0] else {
        panic!("expected chart");
    };
    chart.parts.clone()
}

fn bar_chart_xml(cats: &[&str], vals: &[f64], skip: usize, del_val: bool, del_val2: Option<bool>) -> String {
    let cp: String = cats
        .iter()
        .enumerate()
        .map(|(i, c)| format!(r#"<c:pt idx="{i}"><c:v>{c}</c:v></c:pt>"#))
        .collect();
    let vp: String = vals
        .iter()
        .enumerate()
        .map(|(i, v)| format!(r#"<c:pt idx="{i}"><c:v>{v}</c:v></c:pt>"#))
        .collect();
    let (line_xml, ax2_xml) = if let Some(d2) = del_val2 {
        (
            format!(
                r#"<c:lineChart><c:grouping val="standard"/><c:ser><c:idx val="1"/><c:order val="1"/>
                <c:cat><c:strRef><c:strCache>{cp}</c:strCache></c:strRef></c:cat>
                <c:val><c:numRef><c:numCache>{vp}</c:numCache></c:numRef></c:val>
                </c:ser><c:axId val="30"/><c:axId val="40"/></c:lineChart>"#
            ),
            format!(
                r#"<c:valAx><c:axId val="40"/><c:delete val="{}"/><c:axPos val="r"/></c:valAx>
                <c:catAx><c:axId val="30"/><c:delete val="1"/><c:axPos val="b"/></c:catAx>"#,
                if d2 { 1 } else { 0 }
            ),
        )
    } else {
        (String::new(), String::new())
    };
    format!(
        r#"<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main">
        <c:chart><c:plotArea>
          <c:barChart><c:barDir val="col"/><c:grouping val="clustered"/>
            <c:ser><c:idx val="0"/><c:order val="0"/>
              <c:cat><c:strRef><c:strCache>{cp}</c:strCache></c:strRef></c:cat>
              <c:val><c:numRef><c:numCache>{vp}</c:numCache></c:numRef></c:val>
            </c:ser>
            <c:axId val="10"/><c:axId val="20"/>
          </c:barChart>
          {line_xml}
          <c:catAx><c:axId val="10"/><c:delete val="0"/><c:axPos val="b"/><c:tickLblSkip val="{skip}"/></c:catAx>
          <c:valAx><c:axId val="20"/><c:delete val="{}"/><c:axPos val="l"/><c:majorGridlines/></c:valAx>
          {ax2_xml}
        </c:plotArea></c:chart></c:chartSpace>"#,
        if del_val { 1 } else { 0 }
    )
}

fn texts(parts: &[ShapePart]) -> Vec<String> {
    parts
        .iter()
        .filter_map(|p| p.text.first()?.as_para().map(|para| para.text.to_string()))
        .collect()
}

#[test]
fn cat_axis_honors_tick_lbl_skip_auto_rotates_long_labels_and_hides_deleted_val_axes() {
    // 1. tickLblSkip=2 emits C1, C3, C5, C7 (measured in Word).
    let short_cats = ["C1", "C2", "C3", "C4", "C5", "C6", "C7", "C8"];
    let vals8 = [10.0, 20.0, 15.0, 25.0, 18.0, 22.0, 12.0, 30.0];
    let p2 = open_chart_parts(360.0, 200.0, &bar_chart_xml(&short_cats, &vals8, 2, false, None));
    let t2 = texts(&p2);
    for expected in ["C1", "C3", "C5", "C7"] {
        assert!(t2.iter().any(|s| s == expected), "missing {expected} in {t2:?}");
    }
    for omitted in ["C2", "C4", "C6", "C8"] {
        assert!(!t2.iter().any(|s| s == omitted), "should omit {omitted} in {t2:?}");
    }

    // 2. tickLblSkip=3 emits C1, C4, C7 (measured in Word).
    let p3 = open_chart_parts(360.0, 200.0, &bar_chart_xml(&short_cats, &vals8, 3, false, None));
    let t3 = texts(&p3);
    for expected in ["C1", "C4", "C7"] {
        assert!(t3.iter().any(|s| s == expected), "missing {expected} in {t3:?}");
    }
    assert!(!t3.iter().any(|s| s == "C2" || s == "C3" || s == "C5"));

    // 3. Narrow chart with tickLblSkip=2 and long unbreakable labels rotates labels -45 deg (315 deg)
    //    and suppresses deleted primary & secondary value axis labels.
    let long_cats = [
        "YR00-01a", "YR01-02a", "YR02-03a", "YR03-04a", "YR04-05a", "YR05-06a", "YR06-07a",
        "YR07-08a", "YR08-09a", "YR09-10a", "YR10-11a", "YR11-12a", "YR12-13a",
    ];
    let vals13 = [1400.0; 13];
    let pr = open_chart_parts(229.0, 202.5, &bar_chart_xml(&long_cats, &vals13, 2, true, Some(true)));
    let tr = texts(&pr);
    assert_eq!(
        tr,
        vec!["YR00-01a", "YR02-03a", "YR04-05a", "YR06-07a", "YR08-09a", "YR10-11a", "YR12-13a"],
        "only skipped category labels should render when both value axes are deleted"
    );
    let rot_parts: Vec<&ShapePart> = pr.iter().filter(|p| !p.text.is_empty()).collect();
    assert!(
        rot_parts.iter().all(|p| (p.rot - 315.0).abs() < 0.1 && p.no_wrap),
        "long unbreakable category labels should auto-rotate -45 deg"
    );
}
