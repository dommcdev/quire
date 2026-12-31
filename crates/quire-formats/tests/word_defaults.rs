//! What Word uses where a package leaves out its document defaults (measured in Word): with no
//! `w:rPrDefault` the text is the theme's minor font at 12pt (Aptos without a theme); with no
//! `w:pPrDefault` paragraphs have 8pt after and line spacing of 278/240. An empty default that's
//! present keeps the ECMA-376 defaults (10pt, no spacing). With OpenType features enabled,
//! standard ligatures are inherited only when `w:rPrDefault` is absent.

use std::io::Write as _;

use quire_model::{FontRef, LineSpacing};

const ROOT_RELS: &str = r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#;

/// A package with a one-paragraph body and the given styles part (if any) and theme part (if any).
fn docx(styles: Option<&str>, theme: Option<&str>) -> Vec<u8> {
    let mut ct = String::from(
        r#"<?xml version="1.0"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/>"#,
    );
    let mut rels = String::new();
    if styles.is_some() {
        ct.push_str(r#"<Override PartName="/word/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml"/>"#);
        rels.push_str(r#"<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/>"#);
    }
    if theme.is_some() {
        ct.push_str(r#"<Override PartName="/word/theme/theme1.xml" ContentType="application/vnd.openxmlformats-officedocument.theme+xml"/>"#);
        rels.push_str(r#"<Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/theme" Target="theme/theme1.xml"/>"#);
    }
    ct.push_str("</Types>");
    let doc = r#"<?xml version="1.0" encoding="UTF-8"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p><w:r><w:t>Text</w:t></w:r></w:p><w:sectPr/></w:body></w:document>"#;
    let mut bytes = Vec::new();
    {
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(&mut bytes));
        let opts = zip::write::SimpleFileOptions::default();
        let mut files = vec![
            ("[Content_Types].xml".to_owned(), ct),
            ("_rels/.rels".to_owned(), ROOT_RELS.to_owned()),
            (
                "word/_rels/document.xml.rels".to_owned(),
                format!(
                    r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{rels}</Relationships>"#
                ),
            ),
            ("word/document.xml".to_owned(), doc.to_owned()),
        ];
        if let Some(s) = styles {
            files.push(("word/styles.xml".to_owned(), s.to_owned()));
        }
        if let Some(t) = theme {
            files.push(("word/theme/theme1.xml".to_owned(), t.to_owned()));
        }
        for (name, body) in files {
            z.start_file(name, opts).unwrap();
            z.write_all(body.as_bytes()).unwrap();
        }
        z.finish().unwrap();
    }
    bytes
}

fn styles(defaults: &str) -> String {
    format!(
        r#"<?xml version="1.0"?><w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">{defaults}<w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/></w:style></w:styles>"#
    )
}

const THEME: &str = r#"<?xml version="1.0"?><a:theme xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" name="T"><a:themeElements><a:clrScheme name="T"/><a:fontScheme name="T"><a:majorFont><a:latin typeface="Cambria"/></a:majorFont><a:minorFont><a:latin typeface="Verdana"/></a:minorFont></a:fontScheme><a:fmtScheme name="T"/></a:themeElements></a:theme>"#;

fn is_line(line: &Option<LineSpacing>, m: f32) -> bool {
    matches!(line, Some(LineSpacing::Multiple(v)) if (v - m).abs() < 1e-4)
}

fn aptos() -> Option<FontRef> {
    Some(FontRef::Name("Aptos".into()))
}

#[test]
fn no_styles_part_uses_aptos_12_with_8pt_after_and_278_line_spacing() {
    let d = quire_formats::open(&docx(None, None), "d.docx").unwrap();
    assert_eq!(d.styles.default_chars.fonts.ascii, aptos());
    assert_eq!(d.styles.default_chars.size, Some(24));
    assert_eq!(d.styles.default_para.space_after, Some(160));
    assert!(
        is_line(&d.styles.default_para.line, 278.0 / 240.0),
        "{:?}",
        d.styles.default_para.line
    );
}

#[test]
fn no_theme_part_gives_aptos_and_a_theme_gives_its_minor_font() {
    let themed = quire_formats::open(&docx(Some(&styles("")), Some(THEME)), "d.docx").unwrap();
    assert_eq!(
        themed.styles.default_chars.fonts.ascii,
        Some(FontRef::Name("Verdana".into()))
    );
    let plain = quire_formats::open(&docx(Some(&styles("")), None), "d.docx").unwrap();
    assert_eq!(plain.styles.default_chars.fonts.ascii, aptos());
}

#[test]
fn empty_rpr_default_keeps_ecma_defaults_for_text() {
    let s = styles(
        r#"<w:docDefaults><w:rPrDefault><w:rPr/></w:rPrDefault><w:pPrDefault><w:pPr/></w:pPrDefault></w:docDefaults>"#,
    );
    let d = quire_formats::open(&docx(Some(&s), None), "d.docx").unwrap();
    assert_eq!(d.styles.default_chars.fonts.ascii, None);
    assert_eq!(d.styles.default_chars.size, Some(20), "ECMA-376's 10pt");
    assert_eq!(d.styles.default_chars.kern, None);
    assert_eq!(d.styles.default_chars.ligatures, None);
    assert_eq!(d.styles.default_para.space_after, None);
    assert_eq!(d.styles.default_para.line, None);
}

#[test]
fn missing_rpr_default_is_aptos_12_even_with_a_paragraph_default() {
    let s = styles(r#"<w:docDefaults><w:pPrDefault><w:pPr/></w:pPrDefault></w:docDefaults>"#);
    let d = quire_formats::open(&docx(Some(&s), None), "d.docx").unwrap();
    assert_eq!(d.styles.default_chars.fonts.ascii, aptos());
    assert_eq!(d.styles.default_chars.size, Some(24));
    assert_eq!(d.styles.default_chars.kern, Some(2));
    assert_eq!(d.styles.default_chars.ligatures, Some(true));
    // An empty but present pPrDefault means no spacing.
    assert_eq!(d.styles.default_para.space_after, None);
    assert_eq!(d.styles.default_para.line, None);
}

#[test]
fn regenerated_defaults_keep_the_implicit_opentype_properties() {
    let doc = quire_formats::open(&docx(None, None), "d.docx").unwrap();
    assert!(doc.settings.no_ligatures);
    let saved = quire_formats::save(&doc, quire_formats::SaveFormat::Docx).unwrap();
    let reopened = quire_formats::open(&saved, "d.docx").unwrap();
    assert!(reopened.settings.no_ligatures);
    assert_eq!(reopened.styles.default_chars.kern, Some(2));
    assert_eq!(reopened.styles.default_chars.ligatures, Some(true));
}

#[test]
fn missing_ppr_default_is_8pt_after_and_278_line_spacing() {
    let s = styles(r#"<w:docDefaults><w:rPrDefault><w:rPr/></w:rPrDefault></w:docDefaults>"#);
    let d = quire_formats::open(&docx(Some(&s), None), "d.docx").unwrap();
    assert_eq!(d.styles.default_chars.fonts.ascii, None);
    assert_eq!(d.styles.default_para.space_after, Some(160));
    assert!(is_line(&d.styles.default_para.line, 278.0 / 240.0));
}

/// Word's built-in "Normal Table" (matched by name) ignores its own paragraph formatting; another
/// table style keeps it, whatever its ID (measured in Word).
#[test]
fn built_in_normal_table_ignores_its_paragraph_formatting_by_name() {
    let table = |id: &str, name: &str| {
        format!(r#"<w:style w:type="table" w:default="1" w:styleId="{id}"><w:name w:val="{name}"/><w:pPr><w:spacing w:after="200"/></w:pPr><w:tblPr/></w:style>"#)
    };
    let space_after = |s: &str| {
        let d = quire_formats::open(&docx(Some(&styles(s)), None), "d.docx").unwrap();
        let (conds, _) = d.styles.table_style(d.styles.default_of(quire_model::StyleKind::Table).map(|s| &*s.id).unwrap());
        conds.iter().find(|c| c.kind == Some(quire_model::CondKind::WholeTable)).unwrap().para.space_after
    };
    assert_eq!(space_after(&table("TableNormal", "Normal Table")), None);
    assert_eq!(space_after(&table("TableNormal", "My Table")), Some(200));
    assert_eq!(space_after(&table("MyTable", "Normal Table")), None);
}
