//! `fo:break-after="page"` ends the page, as does any break after, even "auto", on a paragraph that
//! starts a master page; only an automatic style's own counts (measured in Word).

use std::io::{Cursor, Write};

use quire_model::*;

const NS: &str = r#"xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:style="urn:oasis:names:tc:opendocument:xmlns:style:1.0" xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0" xmlns:table="urn:oasis:names:tc:opendocument:xmlns:table:1.0" xmlns:fo="urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0""#;

fn style(name: &str, attrs: &str, para: &str) -> String {
    format!(r#"<style:style style:name="{name}" style:family="paragraph" {attrs}><style:paragraph-properties {para}/></style:style>"#)
}

/// Whether what follows a paragraph of style X, `next`, starts a page.
fn breaks(x: &str, named: &str, next: &str) -> bool {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let mut part = |name: &str, xml: String| {
        zip.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(xml.as_bytes()).unwrap();
    };
    part("mimetype", "application/vnd.oasis.opendocument.text".into());
    part("styles.xml", format!(r#"<office:document-styles {NS}><office:styles>{named}</office:styles><office:master-styles><style:master-page style:name="Standard"/></office:master-styles></office:document-styles>"#));
    part("content.xml", format!(r#"<office:document-content {NS}><office:automatic-styles>{x}</office:automatic-styles><office:body><office:text><text:p>one</text:p><text:p text:style-name="X">two</text:p>{next}</office:text></office:body></office:document-content>"#));
    let doc = quire_formats::open(&zip.finish().unwrap().into_inner(), "a.odt").unwrap();
    let again = quire_formats::open(&quire_formats::save(&doc, quire_formats::SaveFormat::Odt).unwrap(), "b.odt").unwrap();
    let read = |doc: &Document| {
        let mut b = &doc.body[2];
        while let Block::Table(t) = b {
            b = &t.rows[0].cells[0].blocks[0];
        }
        b.as_para().unwrap().props.page_break_before == Some(true)
    };
    assert_eq!(read(&again), read(&doc), "saved");
    read(&doc)
}

#[test]
fn breaks_after() {
    let master = r#"style:master-page-name="Standard""#;
    let (auto, page, p) = (r#"fo:break-after="auto""#, r#"fo:break-after="page""#, "<text:p>three</text:p>");
    assert!(breaks(&style("X", master, auto), "", p));
    assert!(breaks(&style("X", master, page), "", p));
    assert!(breaks(&style("X", "", page), "", p));
    assert!(!breaks(&style("X", "", auto), "", p));
    assert!(!breaks(&style("X", master, r#"fo:break-before="auto""#), "", p));
    // Not from a named style, though the master may be.
    let child = r#"style:parent-style-name="N""#;
    assert!(!breaks("", &style("X", "", page), p));
    assert!(!breaks(&style("X", child, ""), &style("N", "", page), p));
    assert!(!breaks(&style("X", child, ""), &style("N", master, auto), p));
    assert!(breaks(&style("X", child, auto), &style("N", master, ""), p));
    let table = "<table:table><table:table-column/><table:table-row><table:table-cell><text:p>three</text:p></table:table-cell></table:table-row></table:table>";
    assert!(breaks(&style("X", master, auto), "", table));
}
