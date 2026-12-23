//! A paragraph whose automatic style (or a style it's based on) has a master page starts a section
//! on that master's page layout, headers and footers; the text opens on "Standard" (measured in
//! Word). Saving keeps them.

use std::io::{Cursor, Write};

use quire_model::*;

const NS: &str = r#"xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:style="urn:oasis:names:tc:opendocument:xmlns:style:1.0" xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0" xmlns:fo="urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0""#;

/// "one", "two" and "three", of which the second has style X: page layouts `a` and `b` have left
/// margins of 1in and 2in.
fn doc(masters: &str, x: &str, named: &str) -> Vec<u8> {
    let layout = |n: &str, left: &str| {
        format!(r#"<style:page-layout style:name="{n}"><style:page-layout-properties fo:page-width="8.5in" fo:page-height="11in" fo:margin-top="1in" fo:margin-bottom="1in" fo:margin-left="{left}" fo:margin-right="1in"/><style:header-style><style:header-footer-properties fo:min-height="0.5in"/></style:header-style></style:page-layout>"#)
    };
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let mut part = |name: &str, xml: String| {
        zip.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(xml.as_bytes()).unwrap();
    };
    part("mimetype", "application/vnd.oasis.opendocument.text".into());
    part("styles.xml", format!(r#"<office:document-styles {NS}><office:styles><style:style style:name="Standard" style:family="paragraph"/>{named}</office:styles><office:automatic-styles>{}{}</office:automatic-styles><office:master-styles>{masters}</office:master-styles></office:document-styles>"#, layout("a", "1in"), layout("b", "2in")));
    part("content.xml", format!(r#"<office:document-content {NS}><office:automatic-styles>{x}</office:automatic-styles><office:body><office:text><text:p>one</text:p><text:p text:style-name="X">two</text:p><text:p>three</text:p></office:text></office:body></office:document-content>"#));
    zip.finish().unwrap().into_inner()
}

fn master(name: &str, layout: &str, header: &str, more: &str) -> String {
    format!(r#"<style:master-page style:name="{name}" style:page-layout-name="{layout}" {more}><style:header><text:p>{header}</text:p></style:header></style:master-page>"#)
}

fn style(attrs: &str, number: &str) -> String {
    format!(r#"<style:style style:name="X" style:family="paragraph" {attrs}><style:paragraph-properties style:page-number="{number}"/></style:style>"#)
}

/// Each section as "first block, left margin in twips, header, first page's header, first number".
fn sections(bytes: &[u8]) -> Vec<String> {
    let read = |doc: &Document| -> Vec<String> {
        let header = |i: Option<u32>| i.map_or("-".to_owned(), |i| doc.header_footers[i as usize].blocks[0].as_para().unwrap().text.to_string());
        doc.sections()
            .iter()
            .map(|(r, s)| {
                let first = if s.title_page { header(s.headers.first) } else { String::new() };
                format!("{} {} {} {first} {:?}", doc.body[r.start].as_para().unwrap().text, s.margin_left, header(s.headers.default), s.page_num_start)
            })
            .collect()
    };
    let doc = quire_formats::open(bytes, "a.odt").unwrap();
    let again = quire_formats::open(&quire_formats::save(&doc, quire_formats::SaveFormat::Odt).unwrap(), "b.odt").unwrap();
    assert_eq!(read(&again), read(&doc), "saved");
    assert_eq!(again.final_section.margin_top, doc.final_section.margin_top);
    read(&doc)
}

#[test]
fn a_master_page_starts_a_section() {
    let masters = master("B", "b", "HB", "") + &master("Standard", "a", "HA", "");
    assert_eq!(sections(&doc(&masters, &style(r#"style:master-page-name="B""#, "auto"), "")), ["one 1440 HA  None", "two 2880 HB  None"]);
    assert_eq!(sections(&doc(&masters, &style(r#"style:master-page-name="B""#, "5"), "")), ["one 1440 HA  None", "two 2880 HB  Some(5)"]);
    // Not one that isn't there, nor a page number alone.
    assert_eq!(sections(&doc(&masters, &style(r#"style:master-page-name="C""#, "5"), "")).len(), 1);
    assert_eq!(sections(&doc(&masters, &style("", "5"), "")), ["one 1440 HA  None"]);
}

#[test]
fn a_named_style_only_starts_one_through_an_automatic_style() {
    let masters = master("Standard", "a", "HA", "") + &master("B", "b", "HB", "");
    let named = |n: &str| style(r#"style:master-page-name="B""#, "7").replace(r#""X""#, &format!("\"{n}\""));
    assert_eq!(sections(&doc(&masters, "", &named("X"))).len(), 1);
    let x = r#"<style:style style:name="X" style:family="paragraph" style:parent-style-name="N"/>"#;
    assert_eq!(sections(&doc(&masters, x, &named("N")))[1], "two 2880 HB  Some(7)");
}

#[test]
fn a_master_with_a_next_one_is_its_first_page() {
    let masters = master("Standard", "a", "HA", "") + &master("F", "b", "HF", r#"style:next-style-name="Standard""#);
    assert_eq!(sections(&doc(&masters, &style(r#"style:master-page-name="F""#, "auto"), "")), ["one 1440 HA  None", "two 2880 HA HF None"]);
}
