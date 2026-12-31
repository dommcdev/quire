use quire_model::Story;
use std::io::{Cursor, Write};

#[test]
fn only_links_inside_toc_results_suppress_hyperlink_style() {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, xml) in [
        (
            "[Content_Types].xml",
            r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>"#,
        ),
        (
            "_rels/.rels",
            r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#,
        ),
        (
            "word/_rels/document.xml.rels",
            r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/></Relationships>"#,
        ),
        (
            "word/styles.xml",
            r#"<w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
            <w:docDefaults><w:rPrDefault><w:rPr><w:sz w:val="24"/></w:rPr></w:rPrDefault></w:docDefaults>
            <w:style w:type="character" w:styleId="Hiperhivatkozs"><w:name w:val="Hyperlink"/><w:rPr><w:sz w:val="40"/></w:rPr></w:style>
        </w:styles>"#,
        ),
        (
            "word/document.xml",
            r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>
            <w:p><w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText> TOC \h </w:instrText></w:r>
            <w:r><w:fldChar w:fldCharType="separate"/></w:r>
            <w:hyperlink w:anchor="Target"><w:r><w:rPr><w:rStyle w:val="Hiperhivatkozs"/></w:rPr><w:t>Probe</w:t></w:r></w:hyperlink>
            <w:r><w:fldChar w:fldCharType="end"/></w:r></w:p>
            <w:p><w:hyperlink w:anchor="Target"><w:r><w:rPr><w:rStyle w:val="Hiperhivatkozs"/></w:rPr><w:t>Probe</w:t></w:r></w:hyperlink></w:p>
        </w:body></w:document>"#,
        ),
    ] {
        zip.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(xml.as_bytes()).unwrap();
    }
    let doc = quire_formats::open(&zip.finish().unwrap().into_inner(), "toc.docx").unwrap();
    // (The ID of a translated Word: only the name counts.) Word renders the TOC result at 12 pt and the ordinary link at 20 pt.
    let saved = quire_formats::save(&doc, quire_formats::SaveFormat::Docx).unwrap();
    let reopened = quire_formats::open(&saved, "toc.docx").unwrap();
    for doc in [&doc, &reopened] {
        for (index, size) in [(0, 24), (1, 40)] {
            let p = doc.para(Story::Body, &[index]).unwrap();
            let props = p.props_at(0);
            assert_eq!(props.style.as_deref(), Some("Hiperhivatkozs"));
            assert_eq!(props.link.as_deref(), Some("#Target"));
            assert_eq!(doc.styles.resolve_char(None, &props).size, Some(size));
        }
    }
}
