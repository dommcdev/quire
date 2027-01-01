//! Damaged section geometry is replaced on reading (issue #2): Word's pages
//! run from 0.1 to 22 inches. A healthy small page is left alone.
use std::io::{Cursor, Write};

fn docx(sect: &str) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, xml) in [
        ("[Content_Types].xml", r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>"#.to_owned()),
        ("_rels/.rels", r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#.to_owned()),
        ("word/document.xml", format!(r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p><w:r><w:t>x</w:t></w:r></w:p><w:sectPr>{sect}</w:sectPr></w:body></w:document>"#)),
    ] {
        zip.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(xml.as_bytes()).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

#[test]
fn nonsense_page_sizes_are_replaced_and_healthy_ones_kept() {
    let d = quire_formats::docx::read(&docx(
        r#"<w:pgSz w:w="0" w:h="999999"/><w:pgMar w:top="-720" w:right="-1" w:bottom="999999" w:left="1440" w:header="-10" w:footer="999999" w:gutter="-5"/><w:cols w:num="99" w:space="-720"/>"#,
    ))
    .unwrap();
    let s = &d.final_section;
    // 999999 wraps to 16959 twips in 16 bits, as Word prints it.
    assert_eq!((s.page_w, s.page_h), (144, 16959));
    assert_eq!((s.margin_top, s.margin_right, s.margin_bottom, s.margin_left), (720, 0, 16959, 1440));
    assert!(s.exact_top);
    assert_eq!((s.header_dist, s.footer_dist, s.gutter, s.columns, s.column_space), (0, 16959, 0, 16, 0));

    // The smallest page Word allows, with margins that leave no text area.
    let d = quire_formats::docx::read(&docx(
        r#"<w:pgSz w:w="144" w:h="144"/><w:pgMar w:top="72" w:right="72" w:bottom="72" w:left="72" w:header="0" w:footer="0" w:gutter="0"/>"#,
    ))
    .unwrap();
    let s = &d.final_section;
    assert_eq!((s.page_w, s.page_h, s.margin_top, s.margin_bottom), (144, 144, 72, 72));
}
