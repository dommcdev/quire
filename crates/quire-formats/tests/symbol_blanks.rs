//! The blank of a symbol font (`w:sym w:char="F020"`) isn't a space, and a custom footnote mark
//! keeps the symbol font it's in, also after saving.
use quire_model::{Block, Document, FontRef, Paragraph};
use std::io::{Cursor, Write};

fn open(run: &str) -> Document {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let document = format!("<w:document><w:body><w:p><w:r>{run}</w:r></w:p></w:body></w:document>");
    for (name, xml) in [
        ("[Content_Types].xml", r#"<Types><Default Extension="xml" ContentType="application/xml"/></Types>"#),
        ("word/_rels/document.xml.rels", r#"<Relationships><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/footnotes" Target="footnotes.xml"/></Relationships>"#),
        ("word/footnotes.xml", r#"<w:footnotes><w:footnote w:id="1"><w:p/></w:footnote></w:footnotes>"#),
        ("word/document.xml", &document),
    ] {
        zip.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(xml.as_bytes()).unwrap();
    }
    quire_formats::open(&zip.finish().unwrap().into_inner(), "a.docx").unwrap()
}

fn para(d: &Document) -> &Paragraph {
    let Block::Para(p) = &d.body[0] else { panic!() };
    p
}

fn saved(d: &Document) -> Document {
    quire_formats::open(&quire_formats::save(d, quire_formats::SaveFormat::Docx).unwrap(), "a.docx").unwrap()
}

fn in_symbol(p: &Paragraph) -> bool {
    matches!(&p.runs[0].props.fonts.ascii, Some(FontRef::Name(n)) if &**n == "Symbol")
}

#[test]
fn a_symbol_blank_is_no_space() {
    let d = open(r#"<w:sym w:font="Symbol" w:char="F020"/>"#);
    for d in [saved(&d), d] {
        assert_eq!(para(&d).text, "\u{A0}");
        assert!(in_symbol(para(&d)));
    }
}

#[test]
fn a_custom_mark_keeps_its_symbol_font() {
    for (code, mark) in [("F020", " "), ("F061", "α")] {
        let d = open(&format!(r#"<w:footnoteReference w:customMarkFollows="1" w:id="1"/><w:sym w:font="Symbol" w:char="{code}"/>"#));
        for d in [saved(&d), d] {
            assert_eq!(d.footnotes[0].mark.as_deref(), Some(mark));
            assert!(in_symbol(para(&d)));
        }
    }
}
