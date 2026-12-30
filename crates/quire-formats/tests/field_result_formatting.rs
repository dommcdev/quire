//! A field that Word works out again has the formatting of its instruction, unless
//! `\* MERGEFORMAT` keeps that of the last result, and the message for a style that isn't there
//! has that of the mark before the result (measured in Word).
use std::io::{Cursor, Write};

use quire_model::{Inline, Story};

/// The size a field is set in, whose marks, instruction and result have their own.
fn size(field: &str) -> Option<u16> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let ns = r#"xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main""#;
    let mut file = |name: &str, text: String| {
        zip.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(text.as_bytes()).unwrap();
    };
    file("word/_rels/document.xml.rels", r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="s" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/></Relationships>"#.into());
    file("word/styles.xml", format!(r#"<w:styles {ns}><w:style w:type="paragraph" w:styleId="A1"><w:name w:val="My Title"/></w:style></w:styles>"#));
    file("word/document.xml", format!("<w:document {ns}><w:body><w:p>{field}</w:p></w:body></w:document>"));
    let d = quire_formats::open(&zip.finish().unwrap().into_inner(), "a.docx").unwrap();
    let p = d.para(Story::Body, &[0]).unwrap();
    assert!(matches!(p.objects.first(), Some(Inline::Field(_))) || p.fields().len() == 1);
    p.props_at(0).size.map(|s| s as u16)
}

fn complex(instr: &str) -> Option<u16> {
    let run = |size: u32, inner: String| format!(r#"<w:r><w:rPr><w:sz w:val="{size}"/></w:rPr>{inner}</w:r>"#);
    let mark = |size, t: &str| run(size, format!(r#"<w:fldChar w:fldCharType="{t}"/>"#));
    let code = |size, t: &str| run(size, format!(r#"<w:instrText xml:space="preserve">{t}</w:instrText>"#));
    size(&[mark(14, "begin"), code(15, " "), code(16, instr), mark(18, "separate"), run(28, "<w:t>1</w:t>".into()), mark(36, "end")].concat())
}

fn simple(instr: &str) -> Option<u16> {
    size(&format!(r#"<w:fldSimple w:instr=" {instr} "><w:r><w:rPr><w:sz w:val="28"/></w:rPr><w:t>1</w:t></w:r></w:fldSimple>"#))
}

#[test]
fn new_results_are_set_like_the_instruction() {
    for f in ["PAGE", "NUMPAGES", "PAGEREF x", "SEQ x", "STYLEREF &quot;My Title&quot;", "STYLEREF 1"] {
        assert_eq!(complex(f), Some(16), "{f}");
        assert_eq!(complex(&format!("{f} \\* MERGEFORMAT")), Some(28), "{f}");
        assert_eq!(simple(f), None, "{f}");
        assert_eq!(simple(&format!("{f} \\* MERGEFORMAT")), Some(28), "{f}");
    }
    // Word leaves the result of these alone.
    assert_eq!(complex("AUTHOR"), Some(28));
}

#[test]
fn a_missing_style_is_reported_like_the_mark_before_the_result() {
    for f in ["STYLEREF &quot;Your Title&quot;", "STYLEREF Nope \\* MERGEFORMAT"] {
        assert_eq!(complex(f), Some(18), "{f}");
        assert_eq!(simple(f), None, "{f}");
    }
}
