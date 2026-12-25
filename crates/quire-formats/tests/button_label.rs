use std::io::{Cursor, Write};

use quire_model::Story;

#[test]
fn button_uses_label_formatting() {
    // Word modes 11, 14, 15: hidden “Label” adds 0 pt, Arial 18 adds 43.96 pt.
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    zip.start_file(
        "word/document.xml",
        zip::write::SimpleFileOptions::default(),
    )
    .unwrap();
    let button = |props: &str| {
        format!(
            r#"<w:p>
        <w:r><w:fldChar w:fldCharType="begin"/></w:r>
        <w:r><w:instrText xml:space="preserve"> MACROBUTTON Foo </w:instrText></w:r>
        <w:r><w:rPr>{props}</w:rPr><w:instrText>Label</w:instrText></w:r>
        <w:r><w:fldChar w:fldCharType="end"/></w:r></w:p>"#
        )
    };
    let hidden = button("<w:vanish/>");
    let large = button(r#"<w:rFonts w:ascii="Arial"/><w:sz w:val="36"/>"#);
    write!(zip, r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>{hidden}{large}</w:body></w:document>"#).unwrap();
    let doc = quire_formats::open(&zip.finish().unwrap().into_inner(), "a.docx").unwrap();
    assert_eq!(
        doc.para(Story::Body, &[0]).unwrap().props_at(0).hidden,
        Some(true)
    );
    assert_eq!(
        doc.para(Story::Body, &[1]).unwrap().props_at(0).size,
        Some(36)
    );
}
