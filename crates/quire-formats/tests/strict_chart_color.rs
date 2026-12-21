use quire_model::{Inline, Story};
use std::io::{Cursor, Write};

#[test]
fn strict_chart_frame_uses_percentage_luminance() {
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
            <wp:extent cx="2000000" cy="1000000"/>
            <a:graphic><a:graphicData><c:chart r:id="chart"/></a:graphicData></a:graphic>
            </wp:inline></w:drawing></w:r></w:p></w:body></w:document>"#
                .into(),
        ),
        (
            "word/charts/chart1.xml",
            r#"<c:chartSpace><c:chart><c:plotArea/></c:chart>
            <c:spPr><a:ln w="9525"><a:solidFill><a:srgbClr val="000000">
            <a:lumMod val="15%"/><a:lumOff val="85%"/>
            </a:srgbClr></a:solidFill></a:ln></c:spPr></c:chartSpace>"#
                .into(),
        ),
    ] {
        zip.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(xml.as_bytes()).unwrap();
    }
    let bytes = zip.finish().unwrap().into_inner();
    let doc = quire_formats::open(&bytes, "frame.docx").unwrap();
    let p = doc.para(Story::Body, &[0]).unwrap();
    let Inline::Shape(chart) = &p.objects[0] else {
        panic!("expected chart")
    };
    assert_eq!(chart.parts[0].line, Some(0xd9d9d9ff));
}
