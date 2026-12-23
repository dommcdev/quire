//! Which paragraphs a list numbers through their styles, and what lists and levels that aren't
//! defined do (measured in Word).

use std::io::{Cursor, Write};

use quire_model::*;

const NS: &str = r#"xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships""#;

fn style(id: &str, based_on: &str, ppr: &str) -> String {
    let based_on = if based_on.is_empty() { String::new() } else { format!(r#"<w:basedOn w:val="{based_on}"/>"#) };
    format!(r#"<w:style w:type="paragraph" w:styleId="{id}"><w:name w:val="{id}"/>{based_on}<w:pPr>{ppr}</w:pPr></w:style>"#)
}

fn num(id: i32, level: u8) -> String {
    format!(r#"<w:numPr><w:ilvl w:val="{level}"/><w:numId w:val="{id}"/></w:numPr>"#)
}

fn para(style: &str, ppr: &str) -> String {
    let style = if style.is_empty() { String::new() } else { format!(r#"<w:pStyle w:val="{style}"/>"#) };
    format!("<w:p><w:pPr>{style}{ppr}</w:pPr><w:r><w:t>text</w:t></w:r></w:p>")
}

/// Each paragraph's number ("-" for none), left and first-line indent. Lists 1 and 2 use one
/// definition, whose first level names style `linked`; list 3's defines no levels.
fn read(linked: &str, styles: &str, body: &str) -> Vec<String> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let mut part = |name: &str, xml: String| {
        zip.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(xml.as_bytes()).unwrap();
    };
    let rel = |id: &str, kind: &str, to: &str| format!(r#"<Relationship Id="{id}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/{kind}" Target="{to}"/>"#);
    let rels = |r: String| format!(r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{r}</Relationships>"#);
    part("[Content_Types].xml", r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/><Override PartName="/word/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml"/><Override PartName="/word/numbering.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.numbering+xml"/></Types>"#.into());
    part("_rels/.rels", rels(rel("rId1", "officeDocument", "word/document.xml")));
    part("word/_rels/document.xml.rels", rels(rel("rId1", "styles", "styles.xml") + &rel("rId2", "numbering", "numbering.xml")));
    part("word/document.xml", format!("<w:document {NS}><w:body>{body}</w:body></w:document>"));
    part("word/styles.xml", format!("<w:styles {NS}>{styles}</w:styles>"));
    let level = |i: u8, link: &str| format!(r#"<w:lvl w:ilvl="{i}"><w:start w:val="1"/><w:numFmt w:val="decimal"/>{link}<w:lvlText w:val="%{}."/><w:lvlJc w:val="left"/><w:pPr><w:ind w:left="{}" w:hanging="360"/></w:pPr></w:lvl>"#, i + 1, 1440 + 720 * i32::from(i));
    part("word/numbering.xml", format!(r#"<w:numbering {NS}><w:abstractNum w:abstractNumId="0">{}{}</w:abstractNum><w:abstractNum w:abstractNumId="1"/><w:num w:numId="1"><w:abstractNumId w:val="0"/></w:num><w:num w:numId="2"><w:abstractNumId w:val="0"/></w:num><w:num w:numId="3"><w:abstractNumId w:val="1"/></w:num></w:numbering>"#, level(0, &format!(r#"<w:pStyle w:val="{linked}"/>"#)), level(1, "")));
    let doc = quire_formats::open(&zip.finish().unwrap().into_inner(), "a.docx").unwrap();
    let show = |doc: &Document| -> Vec<String> {
        let mut counter = Counter::default();
        (doc.body.iter())
            .map(|b| {
                let p = doc.styles.resolve_para(&b.as_para().unwrap().props, &doc.numbering);
                let label = p.numbering.flatten().and_then(|n| counter.next(&doc.numbering, n));
                format!("{} {} {}", label.as_deref().unwrap_or("-"), p.indent_left.unwrap_or(0), p.indent_first.unwrap_or(0))
            })
            .collect()
    };
    let again = quire_formats::open(&quire_formats::save(&doc, quire_formats::SaveFormat::Docx).unwrap(), "b.docx").unwrap();
    assert_eq!(show(&again), show(&doc), "saved");
    show(&doc)
}

#[test]
fn a_level_numbers_one_style() {
    let three = style("A", "", &num(1, 0)) + &style("B", "", &num(1, 0)) + &style("C", "", &num(2, 0));
    let body = para("A", "") + &para("B", "") + &para("C", "") + &para("A", "");
    // The first, though the others get the level's indents; or the one the level names.
    assert_eq!(read("", &three, &body), ["1. 1440 -360", "- 1440 -360", "- 1440 -360", "2. 1440 -360"]);
    assert_eq!(read("B", &three, &body), ["- 1440 -360", "1. 1440 -360", "- 1440 -360", "- 1440 -360"]);
    // It names a style that isn't on it.
    assert_eq!(read("D", &(three.clone() + &style("D", "", "")), &body)[..2], ["1. 1440 -360", "- 1440 -360"]);
    // Another level is another style's.
    let two = style("A", "", &num(1, 0)) + &style("B", "", &num(1, 1));
    assert_eq!(read("", &two, &(para("A", "") + &para("B", ""))), ["1. 1440 -360", "1. 2160 -360"]);
    // One set on the paragraph counts whatever its style.
    assert_eq!(read("", &three, &(para("A", "") + &para("B", &num(1, 0)))), ["1. 1440 -360", "2. 1440 -360"]);
}

#[test]
fn styles_based_on_the_one_with_the_level_are_numbered_too() {
    let styles = style("A", "", &num(1, 0)) + &style("B", "A", "") + &style("C", "A", &num(1, 0)) + &style("D", "A", &num(2, 0));
    let body = para("A", "") + &para("B", "") + &para("C", "") + &para("D", "");
    assert_eq!(read("", &styles, &body), ["1. 1440 -360", "2. 1440 -360", "3. 1440 -360", "- 1440 -360"]);
}

#[test]
fn a_style_without_the_list_loses_the_indents_before_it() {
    let ind = r#"<w:ind w:left="2000" w:firstLine="700"/>"#;
    let styles = style("A", "", &(num(1, 0) + ind)) + &style("B", "A", &num(0, 0)) + &style("C", "A", &(num(0, 0) + r#"<w:ind w:left="1000"/>"#)) + &style("D", "C", r#"<w:ind w:firstLine="200"/>"#);
    let body = para("A", "") + &para("B", "") + &para("C", "") + &para("D", "");
    assert_eq!(read("", &styles, &body), ["1. 2000 700", "- 0 0", "- 1000 0", "- 1000 200"]);
}

#[test]
fn lists_that_are_not_there_count_together() {
    let body: String = [(9, 0), (9, 0), (8, 0), (9, 1), (9, 0), (1, 0), (9, 0)].map(|(id, l)| para("", &num(id, l))).concat();
    assert_eq!(read("", "", &body), ["1. 720 -720", "2. 720 -720", "1. 720 -720", "1. 1440 -720", "2. 720 -720", "1. 1440 -360", "3. 720 -720"]);
}
