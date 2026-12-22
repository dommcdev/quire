use quire_model::{Inline, Story, units};
use std::io::{Cursor, Write};

fn open_docx(body: &str, sect: &str, header: Option<&str>) -> quire_model::Document {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opt = zip::write::SimpleFileOptions::default();
    let hdr_ref = if header.is_some() { r#"<w:headerReference w:type="default" r:id="rId1"/>"# } else { "" };
    let doc_xml = format!(
        r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"
        xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"
        xmlns:v="urn:schemas-microsoft-com:vml" xmlns:o="urn:schemas-microsoft-com:office:office">
        <w:body>{body}<w:sectPr>{hdr_ref}{sect}</w:sectPr></w:body></w:document>"#
    );
    zip.start_file("word/document.xml", opt).unwrap();
    zip.write_all(doc_xml.as_bytes()).unwrap();
    if let Some(hdr) = header {
        let rels = r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
            <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/header" Target="header1.xml"/>
        </Relationships>"#;
        zip.start_file("word/_rels/document.xml.rels", opt).unwrap();
        zip.write_all(rels.as_bytes()).unwrap();
        let hdr_xml = format!(
            r#"<w:hdr xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"
            xmlns:v="urn:schemas-microsoft-com:vml" xmlns:o="urn:schemas-microsoft-com:office:office">{hdr}</w:hdr>"#
        );
        zip.start_file("word/header1.xml", opt).unwrap();
        zip.write_all(hdr_xml.as_bytes()).unwrap();
    }
    quire_formats::open(&zip.finish().unwrap().into_inner(), "vml_rel.docx").unwrap()
}

fn shape_pt(doc: &quire_model::Document, story: Story) -> (f32, f32) {
    let p = doc.para(story, &[0]).unwrap();
    let Inline::Shape(sh) = &p.objects[0] else { panic!("expected shape") };
    (units::emu_to_pt(sh.cx), units::emu_to_pt(sh.cy))
}

#[test]
fn vml_mso_percent_size_resolves_against_target_and_headers() {
    // 1. 40% of margin width on A4 (595.3pt - 2*70.85pt = 453.6pt -> 181.44pt);
    // mso-fit-shape-to-text:t keeps CSS height (110.6pt) rather than applying mso-height-percent.
    let sect_a4 = r#"<w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1417" w:right="1417" w:bottom="1417" w:left="1417"/>"#;
    let doc = open_docx(
        r#"<w:p><w:r><w:pict><v:shape id="s1" style="position:absolute;width:186.35pt;height:110.6pt;mso-width-percent:400;mso-height-percent:200;mso-width-relative:margin;mso-height-relative:margin"><v:textbox style="mso-fit-shape-to-text:t"><w:txbxContent><w:p/></w:txbxContent></v:textbox></v:shape></w:pict></w:r></w:p>"#,
        sect_a4,
        None,
    );
    let (w, h) = shape_pt(&doc, Story::Body);
    assert!((w - 181.44).abs() < 0.05, "expected 181.44pt, got {w}");
    assert!((h - 110.6).abs() < 0.05, "expected CSS 110.6pt under fit-to-text, got {h}");

    // 2. Omitted mso-width-relative / mso-height-relative defaults to page (measured in Word),
    // and resolves inside headers/footers as well as body: 92% x 94% of Letter (612 x 792pt).
    let sect_letter = r#"<w:pgSz w:w="12240" w:h="15840"/><w:pgMar w:top="1693" w:right="1134" w:bottom="1134" w:left="1134"/>"#;
    let doc_hdr = open_docx(
        "<w:p/>",
        sect_letter,
        Some(r#"<w:p><w:r><w:pict><v:roundrect id="s2" style="position:absolute;width:545.6pt;height:751.35pt;mso-width-percent:920;mso-height-percent:940;mso-position-horizontal-relative:margin;mso-position-vertical-relative:margin"/></w:pict></w:r></w:p>"#),
    );
    let (w, h) = shape_pt(&doc_hdr, Story::HeaderFooter(0));
    assert!((w - 563.04).abs() < 0.05, "expected 92% of 612pt = 563.04pt, got {w}");
    assert!((h - 744.48).abs() < 0.05, "expected 94% of 792pt = 744.48pt, got {h}");

    // 3. Margin-area relative targets (left-margin-area / top-margin-area) and zero percent fallback.
    let sect_600 = r#"<w:pgSz w:w="12000" w:h="16000"/><w:pgMar w:top="2000" w:right="2000" w:bottom="2000" w:left="2000"/>"#;
    let doc_area = open_docx(
        r#"<w:p><w:r><w:pict><v:rect id="s3" style="position:absolute;width:100pt;height:100pt;mso-width-percent:500;mso-height-percent:500;mso-width-relative:left-margin-area;mso-height-relative:top-margin-area"/></w:pict></w:r></w:p>"#,
        sect_600,
        None,
    );
    let (w, h) = shape_pt(&doc_area, Story::Body);
    assert!((w - 50.0).abs() < 0.05, "expected 50% of 100pt left margin, got {w}");
    assert!((h - 50.0).abs() < 0.05, "expected 50% of 100pt top margin, got {h}");

    let doc_zero = open_docx(
        r#"<w:p><w:r><w:pict><v:rect id="s4" style="position:absolute;width:100pt;height:100pt;mso-width-percent:0;mso-height-percent:0;mso-width-relative:margin;mso-height-relative:margin"/></w:pict></w:r></w:p>"#,
        sect_600,
        None,
    );
    let (w, h) = shape_pt(&doc_zero, Story::Body);
    assert!((w - 100.0).abs() < 0.05, "0 percent must fall back to CSS width, got {w}");
    assert!((h - 100.0).abs() < 0.05, "0 percent must fall back to CSS height, got {h}");
}
