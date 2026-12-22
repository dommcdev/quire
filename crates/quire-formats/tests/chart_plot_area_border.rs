use quire_model::{Geom, Inline, LineDash, ShapePart, Story};
use std::io::{Cursor, Write};

fn open_chart_parts(chart_xml: &str) -> Vec<ShapePart> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let rel = "http://purl.oclc.org/ooxml/officeDocument/relationships";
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
            r#"<w:document><w:body><w:p><w:r><w:drawing><wp:inline>
            <wp:extent cx="5486400" cy="3200400"/>
            <a:graphic><a:graphicData><c:chart r:id="chart"/></a:graphicData></a:graphic>
            </wp:inline></w:drawing></w:r></w:p></w:body></w:document>"#
                .into(),
        ),
        ("word/charts/chart1.xml", chart_xml.to_owned()),
    ] {
        zip.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(xml.as_bytes()).unwrap();
    }
    let bytes = zip.finish().unwrap().into_inner();
    let doc = quire_formats::open(&bytes, "chart_border.docx").unwrap();
    let p = doc.para(Story::Body, &[0]).unwrap();
    let Inline::Shape(chart) = &p.objects[0] else {
        panic!("expected chart");
    };
    chart.parts.clone()
}

#[test]
fn chart_plot_area_and_frame_borders_honor_width_color_and_dash() {
    // Word renders c:plotArea/c:spPr/a:ln at w=38100 EMU (3.0 pt) with prstDash=lgDashDot,
    // and c:chartSpace/c:spPr/a:ln at w=57150 EMU (4.5 pt) with prstDash=sysDash.
    let parts = open_chart_parts(
        r#"<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main">
        <c:chart><c:plotArea>
          <c:lineChart>
            <c:grouping val="standard"/>
            <c:ser><c:idx val="0"/><c:order val="0"/>
              <c:cat><c:strRef><c:strCache><c:pt idx="0"><c:v>A</c:v></c:pt><c:pt idx="1"><c:v>B</c:v></c:pt></c:strCache></c:strRef></c:cat>
              <c:val><c:numRef><c:numCache><c:pt idx="0"><c:v>2</c:v></c:pt><c:pt idx="1"><c:v>5</c:v></c:pt></c:numCache></c:numRef></c:val>
            </c:ser>
          </c:lineChart>
          <c:catAx/><c:valAx><c:majorGridlines/></c:valAx>
          <c:spPr>
            <a:noFill/>
            <a:ln w="38100"><a:solidFill><a:srgbClr val="F4B183"/></a:solidFill><a:prstDash val="lgDashDot"/></a:ln>
          </c:spPr>
        </c:plotArea></c:chart>
        <c:spPr>
          <a:solidFill><a:srgbClr val="FFFFFF"/></a:solidFill>
          <a:ln w="57150"><a:solidFill><a:srgbClr val="2E75B6"/></a:solidFill><a:prstDash val="sysDash"/></a:ln>
        </c:spPr>
        </c:chartSpace>"#,
    );

    let frame = &parts[0];
    assert_eq!(frame.rect, [0.0, 0.0, 1.0, 1.0]);
    assert_eq!(frame.line, Some(0x2E75B6FF));
    assert!((frame.line_w - 4.5).abs() < 1e-3, "got {}", frame.line_w);
    assert_eq!(frame.effects.line_dash, LineDash::SysDash);

    let plot_border = parts
        .iter()
        .find(|p| matches!(p.geom, Geom::Preset(ref n, _) if n.as_ref() == "rect") && p.line == Some(0xF4B183FF))
        .expect("missing plot area border");
    assert_eq!(plot_border.fill, None);
    assert!((plot_border.line_w - 3.0).abs() < 1e-3, "got {}", plot_border.line_w);
    assert_eq!(plot_border.effects.line_dash, LineDash::LongDashDot);
    assert!(plot_border.rect[0] > 0.0 && plot_border.rect[2] < 1.0 && plot_border.rect[3] < 1.0);

    // When a:ln omits @w, Word uses a 0.75 pt solid border; a:noFill suppresses the outer frame.
    let default_parts = open_chart_parts(
        r#"<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main">
        <c:chart><c:plotArea>
          <c:barChart><c:barDir val="col"/><c:grouping val="clustered"/>
            <c:ser><c:idx val="0"/><c:order val="0"/>
              <c:cat><c:strRef><c:strCache><c:pt idx="0"><c:v>A</c:v></c:pt><c:pt idx="1"><c:v>B</c:v></c:pt></c:strCache></c:strRef></c:cat>
              <c:val><c:numRef><c:numCache><c:pt idx="0"><c:v>3</c:v></c:pt><c:pt idx="1"><c:v>7</c:v></c:pt></c:numCache></c:numRef></c:val>
            </c:ser>
          </c:barChart>
          <c:catAx/><c:valAx><c:majorGridlines/></c:valAx>
          <c:spPr>
            <a:noFill/>
            <a:ln><a:solidFill><a:srgbClr val="B3B3B3"/></a:solidFill></a:ln>
          </c:spPr>
        </c:plotArea></c:chart>
        <c:spPr><a:noFill/><a:ln><a:noFill/></a:ln></c:spPr>
        </c:chartSpace>"#,
    );

    assert!(!default_parts.iter().any(|p| matches!(p.geom, Geom::Preset(ref n, _) if n.as_ref() == "rect") && p.rect == [0.0, 0.0, 1.0, 1.0] && p.line.is_some()));
    let default_border = default_parts
        .iter()
        .find(|p| matches!(p.geom, Geom::Preset(ref n, _) if n.as_ref() == "rect") && p.line == Some(0xB3B3B3FF))
        .expect("missing default-width plot area border");
    assert!((default_border.line_w - 0.75).abs() < 1e-3, "got {}", default_border.line_w);
    assert_eq!(default_border.effects.line_dash, LineDash::Solid);
}
