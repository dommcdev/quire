//! A document whose styles are kept up to date with its template's (`w:linkStyles`) opens with
//! those of Word's own template when it names no other: that only has the default styles (measured
//! in Word).

use std::io::{Cursor, Read, Write};

use quire_model::*;

const W: &str = r#"xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships""#;
const STYLES: &str = r#"<w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii="Georgia" w:hAnsi="Georgia"/><w:sz w:val="18"/></w:rPr></w:rPrDefault><w:pPrDefault/></w:docDefaults><w:style w:type="paragraph" w:default="1" w:styleId="Standard"><w:name w:val="Normal"/><w:pPr><w:ind w:left="300"/><w:jc w:val="both"/></w:pPr><w:rPr><w:sz w:val="16"/></w:rPr></w:style><w:style w:type="paragraph" w:styleId="H1"><w:name w:val="heading 1"/><w:pPr><w:ind w:left="300"/></w:pPr><w:rPr><w:sz w:val="16"/></w:rPr></w:style><w:style w:type="table" w:default="1" w:styleId="T"><w:name w:val="Normal Table"/><w:tblPr><w:tblCellMar><w:left w:w="300" w:type="dxa"/></w:tblCellMar></w:tblPr></w:style>"#;

fn docx(settings: &str) -> Vec<u8> {
    const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    const CT: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml";
    let rels = |r: &str| format!(r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{r}</Relationships>"#);
    let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, text) in [
        ("[Content_Types].xml", format!(r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Override PartName="/word/document.xml" ContentType="{CT}.document.main+xml"/><Override PartName="/word/styles.xml" ContentType="{CT}.styles+xml"/><Override PartName="/word/settings.xml" ContentType="{CT}.settings+xml"/></Types>"#)),
        ("_rels/.rels", rels(&format!(r#"<Relationship Id="rId1" Type="{REL}/officeDocument" Target="word/document.xml"/>"#))),
        ("word/_rels/document.xml.rels", rels(&format!(r#"<Relationship Id="rId1" Type="{REL}/styles" Target="styles.xml"/><Relationship Id="rId2" Type="{REL}/settings" Target="settings.xml"/>"#))),
        ("word/document.xml", format!("<w:document {W}><w:body><w:p><w:r><w:t>Text</w:t></w:r></w:p><w:sectPr/></w:body></w:document>")),
        ("word/styles.xml", format!("<w:styles {W}>{STYLES}</w:styles>")),
        ("word/settings.xml", format!("<w:settings {W}>{settings}</w:settings>")),
    ] {
        z.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(text.as_bytes()).unwrap();
    }
    z.finish().unwrap().into_inner()
}

/// Size and indent of Normal and of heading 1, and the left cell margin of tables.
fn styles(doc: &Document) -> [Option<i32>; 5] {
    let of = |id: &str| doc.styles.styles.iter().find(|s| &*s.id == id).unwrap();
    let both = |id| [of(id).chars.size.map(i32::from), of(id).para.indent_left];
    let [[a, b], [c, d]] = [both("Standard"), both("H1")];
    [a, b, c, d, of("T").table.as_ref().unwrap().cell_margins.left]
}

#[test]
fn normal_is_word_s_own_and_the_other_styles_stay() {
    let bytes = docx("<w:linkStyles/>");
    let doc = quire_formats::open(&bytes, "a.docx").unwrap();
    assert_eq!(styles(&doc), [Some(24), None, Some(16), Some(300), Some(108)]);
    let normal = doc.styles.styles.iter().find(|s| &*s.id == "Standard").unwrap();
    assert_eq!((normal.para.space_after, normal.para.line, normal.para.align), (Some(160), Some(LineSpacing::Multiple(278.0 / 240.0)), None));
    assert_eq!(doc.styles.default_chars.size, Some(18));

    // The file keeps its own, and opens the same again.
    let saved = quire_formats::save(&doc, quire_formats::SaveFormat::Docx).unwrap();
    let mut xml = String::new();
    zip::ZipArchive::new(Cursor::new(&saved)).unwrap().by_name("word/styles.xml").unwrap().read_to_string(&mut xml).unwrap();
    assert!(xml.contains(r#"<w:jc w:val="both"/>"#), "{xml}");
    assert_eq!(styles(&quire_formats::open(&saved, "a.docx").unwrap()), styles(&doc));
}

#[test]
fn styles_stay_without_the_setting_or_with_another_template() {
    for settings in ["", r#"<w:linkStyles w:val="0"/>"#, r#"<w:attachedTemplate r:id="rId9"/><w:linkStyles/>"#] {
        let doc = quire_formats::open(&docx(settings), "a.docx").unwrap();
        assert_eq!(styles(&doc), [Some(16), Some(300), Some(16), Some(300), Some(300)], "{settings}");
    }
}
