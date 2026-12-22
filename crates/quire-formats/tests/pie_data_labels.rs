use quire_model::{Geom, Inline, ShapePart, Story};
use std::io::{Cursor, Write};

fn open_pie_parts(w_pt: f32, h_pt: f32, chart_xml: &str) -> Vec<ShapePart> {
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
    let doc = quire_formats::open(&bytes, "pie_labels.docx").unwrap();
    let p = doc.para(Story::Body, &[0]).unwrap();
    let Inline::Shape(chart) = &p.objects[0] else {
        panic!("expected chart");
    };
    chart.parts.clone()
}

fn pie_radius_pt(parts: &[ShapePart], cx: f32, cy: f32) -> f32 {
    let slice = parts
        .iter()
        .find(|p| matches!(p.geom, Geom::Paths(..)) && p.fill.is_some())
        .expect("pie slice");
    let Geom::Paths(ps) = &slice.geom else {
        unreachable!()
    };
    let first = ps[0].2.trim_start_matches('M');
    let mut coords = first.split_whitespace();
    let x: f32 = coords.next().unwrap().parse().unwrap();
    let y: f32 = coords.next().unwrap().parse().unwrap();
    (x - cx).hypot(y - cy)
}

fn pie_xml(group_dlbls: &str, ser_dlbls: &str, cats: &[&str], vals: &[f64]) -> String {
    let cat_pts: String = cats
        .iter()
        .enumerate()
        .map(|(i, c)| format!(r#"<c:pt idx="{i}"><c:v>{c}</c:v></c:pt>"#))
        .collect();
    let val_pts: String = vals
        .iter()
        .enumerate()
        .map(|(i, v)| format!(r#"<c:pt idx="{i}"><c:v>{v}</c:v></c:pt>"#))
        .collect();
    format!(
        r#"<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main">
        <c:chart><c:autoTitleDeleted val="1"/><c:plotArea><c:pieChart><c:varyColors val="1"/>
          <c:ser><c:idx val="0"/><c:order val="0"/>{ser_dlbls}
            <c:cat><c:strRef><c:strCache>{cat_pts}</c:strCache></c:strRef></c:cat>
            <c:val><c:numRef><c:numCache>{val_pts}</c:numCache></c:numRef></c:val>
          </c:ser>
          {group_dlbls}
        </c:pieChart></c:plotArea></c:chart></c:chartSpace>"#
    )
}

#[test]
fn pie_data_labels_compose_flags_override_group_and_shrink_radius_like_word() {
    let (w, h) = (400.0, 240.0);

    // 1. dLblPos="ctr": Word keeps full radius (109.0 pt for 400x240) and centers labels inside.
    let ctr = open_pie_parts(
        w,
        h,
        &pie_xml(
            "",
            r#"<c:dLbls><c:dLblPos val="ctr"/><c:showVal val="1"/><c:showCatName val="0"/></c:dLbls>"#,
            &["Alpha", "Beta", "Gamma", "Delta"],
            &[10.0, 20.0, 30.0, 40.0],
        ),
    );
    let r_ctr = pie_radius_pt(&ctr, w / 2.0, h / 2.0);
    assert!((r_ctr - 109.0).abs() < 0.5, "ctr radius {r_ctr} != 109.0");

    // 2. Series-level showVal="0" + showCatName="1" overrides group-level showVal="1";
    //    dLblPos="outEnd" shrinks radius by min(w,h)/16 (15.0 pt -> 94.0 pt) and places labels outside.
    let out = open_pie_parts(
        w,
        h,
        &pie_xml(
            r#"<c:dLbls><c:dLblPos val="bestFit"/><c:showVal val="1"/><c:showCatName val="0"/></c:dLbls>"#,
            r#"<c:dLbls><c:dLblPos val="outEnd"/><c:showVal val="0"/><c:showCatName val="1"/></c:dLbls>"#,
            &["Alpha", "Beta", "Gamma", "Delta"],
            &[10.0, 20.0, 30.0, 40.0],
        ),
    );
    let r_out = pie_radius_pt(&out, w / 2.0, h / 2.0);
    assert!((r_out - 94.0).abs() < 0.5, "outEnd radius {r_out} != 94.0");
    let labels: Vec<(&ShapePart, String)> = out
        .iter()
        .filter_map(|p| p.text.first()?.as_para().map(|para| (p, para.text.to_string())))
        .collect();
    assert!(labels.iter().any(|(_, t)| t == "Alpha"), "expected category label: {labels:?}");
    assert!(!labels.iter().any(|(_, t)| t == "10"), "series showVal=0 must override group showVal=1");
    let alpha = labels.iter().find(|(_, t)| t == "Alpha").unwrap().0;
    let lx = (alpha.rect[0] + alpha.rect[2] / 2.0) * w;
    let ly = (alpha.rect[1] + alpha.rect[3] / 2.0) * h;
    assert!((lx - w / 2.0).hypot(ly - h / 2.0) > r_out, "outEnd label must sit outside pie");

    // 3. bestFit with showCatName=1 + showVal=1 joins them with ", " and moves long labels outside narrow slices.
    let best = open_pie_parts(
        w,
        h,
        &pie_xml(
            "",
            r#"<c:dLbls><c:dLblPos val="bestFit"/><c:showCatName val="1"/><c:showVal val="1"/></c:dLbls>"#,
            &["Long Label One", "Long Label Two", "Long Label Three", "Long Label Four", "Long Label Five", "Long Label Six", "Long Label Seven", "Long Label Eight"],
            &[2.0; 8],
        ),
    );
    let r_best = pie_radius_pt(&best, w / 2.0, h / 2.0);
    assert!((r_best - 94.0).abs() < 0.5, "bestFit radius {r_best} != 94.0");
    let first_lbl = best
        .iter()
        .find(|p| p.text.iter().any(|b| b.as_para().is_some_and(|para| para.text.as_str() == "Long Label One, 2")))
        .expect("expected composed 'Category, Value' label");
    let bx = (first_lbl.rect[0] + first_lbl.rect[2] / 2.0) * w;
    let by = (first_lbl.rect[1] + first_lbl.rect[3] / 2.0) * h;
    assert!((bx - w / 2.0).hypot(by - h / 2.0) > r_best, "long bestFit label must sit outside narrow slice");
}
