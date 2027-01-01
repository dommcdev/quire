//! A content control bound to an empty value shows its placeholder's text from the glossary, or
//! five spaces when it has none, never its stored text (measured in Word: Arial 11 pt, the text
//! after the control starts 15.3 pt on). A document property that isn't set counts as empty; a
//! `customXml` node that isn't there keeps the stored text.

use std::io::Write as _;

use quire_model::Block;

const W: &str = r#"xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main""#;
const TITLE: &str = r#"<w:dataBinding w:xpath="/ns0:coreProperties[1]/ns1:title[1]" w:storeItemID="{6C3C8BC8-F283-45AE-878A-BAB7291924A1}"/>"#;

/// The document `body` with glossary entries `One` and `Two` (two paragraphs) and no title.
fn open(body: &str) -> quire_model::Document {
    let rels = |inner: &str| {
        format!(
            r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{inner}</Relationships>"#
        )
    };
    let entry = |name: &str, paras: &str| {
        format!(
            r#"<w:docPart><w:docPartPr><w:name w:val="{name}"/></w:docPartPr><w:docPartBody>{paras}</w:docPartBody></w:docPart>"#
        )
    };
    let glossary = entry("One", r#"<w:p><w:pPr><w:jc w:val="right"/></w:pPr><w:r><w:rPr><w:b/></w:rPr><w:t>[Hint]</w:t></w:r></w:p>"#)
        + &entry("Two", r#"<w:p><w:pPr><w:jc w:val="right"/></w:pPr><w:r><w:t>[A]</w:t></w:r></w:p><w:p><w:r><w:t>[B]</w:t></w:r></w:p>"#);
    let files = [
        ("[Content_Types].xml", r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>"#.to_owned()),
        ("_rels/.rels", rels(r#"<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/>"#)),
        ("word/_rels/document.xml.rels", rels(r#"<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/glossaryDocument" Target="glossary/document.xml"/>"#)),
        ("word/document.xml", format!("<w:document {W}><w:body>{body}<w:sectPr/></w:body></w:document>")),
        ("word/glossary/document.xml", format!("<w:glossaryDocument {W}><w:docParts>{glossary}</w:docParts></w:glossaryDocument>")),
        ("docProps/core.xml", r#"<cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties"/>"#.to_owned()),
    ];
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (name, xml) in files {
        z.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        z.write_all(xml.as_bytes()).unwrap();
    }
    quire_formats::open(&z.finish().unwrap().into_inner(), "empty.docx").unwrap()
}

fn sdt(pr: &str, content: &str) -> String {
    format!(
        "<w:sdt><w:sdtPr>{pr}{TITLE}<w:text/></w:sdtPr><w:sdtContent>{content}</w:sdtContent></w:sdt>"
    )
}

fn placeholder(name: &str) -> String {
    format!(r#"<w:placeholder><w:docPart w:val="{name}"/></w:placeholder>"#)
}

const STORED: &str = "<w:r><w:t>stored</w:t></w:r>";

#[test]
fn an_empty_inline_control_shows_its_placeholder_or_five_spaces() {
    let shows = |pr: &str, content: &str| {
        let doc = open(&format!(
            "<w:p><w:r><w:t>(</w:t></w:r>{}<w:r><w:t>)</w:t></w:r></w:p>",
            sdt(pr, content)
        ));
        let Block::Para(p) = &doc.body[0] else {
            panic!("paragraph")
        };
        p.text.to_string()
    };
    assert_eq!(shows("", STORED), "(     )");
    assert_eq!(shows(&placeholder("Gone"), STORED), "(     )");
    assert_eq!(shows(&placeholder("One"), STORED), "([Hint])");
    // Several paragraphs don't fit in a line.
    assert_eq!(shows(&placeholder("Two"), STORED), "()");
    // A placeholder already in the content stays, whatever its text.
    let showing = placeholder("One") + "<w:showingPlcHdr/>";
    assert_eq!(shows(&showing, STORED), "(stored)");
    assert_eq!(shows(&showing, ""), "([Hint])");
    // `w:showingPlcHdr` is a boolean (measured in Word): only a bare element, `1`, `true`
    // and `on` keep the stored placeholder; `0`, `false` and `off` show the glossary's.
    for val in ["1", "true", "on"] {
        let pr = placeholder("One") + &format!(r#"<w:showingPlcHdr w:val="{val}"/>"#);
        assert_eq!(shows(&pr, STORED), "(stored)", "{val}");
    }
    for val in ["0", "false", "off"] {
        let pr = placeholder("One") + &format!(r#"<w:showingPlcHdr w:val="{val}"/>"#);
        assert_eq!(shows(&pr, STORED), "([Hint])", "{val}");
    }
}

#[test]
fn a_binding_to_no_property_keeps_the_stored_text() {
    // Measured in Word: an absent known property (`keywords`) is an empty value, but a node
    // that isn't a property (`nodata`) selects nothing, whatever `w:showingPlcHdr` says.
    let bound = |name: &str| {
        let body = format!(
            r#"<w:p><w:sdt><w:sdtPr><w:dataBinding w:xpath="/ns0:coreProperties[1]/ns1:{name}[1]" w:storeItemID="{{6C3C8BC8-F283-45AE-878A-BAB7291924A1}}"/><w:text/></w:sdtPr><w:sdtContent>{STORED}</w:sdtContent></w:sdt></w:p>"#
        );
        let doc = open(&body);
        let Block::Para(p) = &doc.body[0] else {
            panic!("paragraph")
        };
        p.text.to_string()
    };
    assert_eq!(bound("keywords"), "     ");
    assert_eq!(bound("nodata"), "stored");
}

#[test]
fn a_block_controls_last_placeholder_paragraph_keeps_the_stored_alignment() {
    let doc = open(&sdt(
        &placeholder("Two"),
        &format!(r#"<w:p><w:pPr><w:jc w:val="center"/></w:pPr>{STORED}</w:p>"#),
    ));
    let paras: Vec<_> = doc
        .body
        .iter()
        .filter_map(|b| match b {
            Block::Para(p) => Some((p.text.to_string(), p.props.align)),
            _ => None,
        })
        .take(2)
        .collect();
    use quire_model::Align;
    assert_eq!(
        paras,
        [
            ("[A]".into(), Some(Align::Right)),
            ("[B]".into(), Some(Align::Center))
        ]
    );
}
