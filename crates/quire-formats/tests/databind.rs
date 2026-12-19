//! Data-bound content controls show what Word shows: the value of the data store their binding
//! selects (formatted for a date, or the display text of a list item), in place of the stored
//! content. A missing data store keeps the stored text, except for a date control.

use std::io::Write as _;

use quire_model::Block;

const ROOT_RELS: &str = r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#;

/// A `customXml` data store `n` with item ID `id` and content `xml`.
fn store(n: u32, id: &str, xml: &str) -> Vec<(String, String)> {
    vec![
        (format!("customXml/item{n}.xml"), xml.to_owned()),
        (
            format!("customXml/itemProps{n}.xml"),
            format!(
                r#"<?xml version="1.0"?><ds:datastoreItem xmlns:ds="http://schemas.openxmlformats.org/officeDocument/2006/customXml" ds:itemID="{id}"/>"#
            ),
        ),
        (
            format!("customXml/_rels/item{n}.xml.rels"),
            format!(
                r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/customXmlProps" Target="itemProps{n}.xml"/></Relationships>"#
            ),
        ),
    ]
}

/// A package whose document body is `body`, with `parts` alongside it.
fn docx(body: &str, parts: Vec<(String, String)>) -> Vec<u8> {
    let ct = r#"<?xml version="1.0"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>"#;
    let doc = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>{body}<w:sectPr/></w:body></w:document>"#
    );
    let mut files = vec![
        ("[Content_Types].xml".to_owned(), ct.to_owned()),
        ("_rels/.rels".to_owned(), ROOT_RELS.to_owned()),
        ("word/document.xml".to_owned(), doc),
    ];
    files.extend(parts);
    let mut bytes = Vec::new();
    {
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(&mut bytes));
        let opts = zip::write::SimpleFileOptions::default();
        for (name, body) in files {
            z.start_file(name, opts).unwrap();
            z.write_all(body.as_bytes()).unwrap();
        }
        z.finish().unwrap();
    }
    bytes
}

/// The document's text for `body` with `parts`.
fn text(body: &str, parts: Vec<(String, String)>) -> String {
    quire_formats::open(&docx(body, parts), "bound.docx")
        .unwrap()
        .plain_text()
}

const TITLE_STORE: &str = "{AAAAAAAA-0000-0000-0000-000000000001}";
const MISSING_STORE: &str = "{BBBBBBBB-0000-0000-0000-000000000002}";

#[test]
fn block_control_shows_its_bound_value_not_its_stored_text() {
    let parts = store(
        1,
        TITLE_STORE,
        r#"<root xmlns="urn:t"><title>Bound Title</title></root>"#,
    );
    let body = format!(
        r#"<w:sdt><w:sdtPr><w:alias w:val="Title"/><w:dataBinding w:xpath="/ns0:root[1]/ns0:title[1]" w:storeItemID="{TITLE_STORE}"/><w:text/></w:sdtPr><w:sdtContent><w:p><w:r><w:t>Stored</w:t></w:r></w:p></w:sdtContent></w:sdt><w:p><w:r><w:t>After</w:t></w:r></w:p>"#
    );
    let t = text(&body, parts);
    assert!(t.contains("Bound Title"), "{t:?}");
    assert!(!t.contains("Stored"), "{t:?}");
    assert!(t.contains("After"), "{t:?}");
}

#[test]
fn inline_control_keeps_stored_text_without_its_store_and_empties_for_a_missing_node() {
    let parts = store(1, TITLE_STORE, r#"<root><title>Bound</title></root>"#);
    let body = format!(
        r#"<w:p><w:sdt><w:sdtPr><w:dataBinding w:xpath="/root/x" w:storeItemID="{MISSING_STORE}"/><w:text/></w:sdtPr><w:sdtContent><w:r><w:t>Kept</w:t></w:r></w:sdtContent></w:sdt></w:p><w:p><w:sdt><w:sdtPr><w:dataBinding w:xpath="/root/absent" w:storeItemID="{TITLE_STORE}"/><w:text/></w:sdtPr><w:sdtContent><w:r><w:t>Gone</w:t></w:r></w:sdtContent></w:sdt></w:p>"#
    );
    let t = text(&body, parts);
    assert!(t.contains("Kept"), "{t:?}");
    assert!(!t.contains("Gone"), "{t:?}");
}

#[test]
fn placeholder_control_with_an_empty_value_keeps_its_placeholder() {
    let parts = store(1, TITLE_STORE, r#"<root><title/></root>"#);
    let body = format!(
        r#"<w:sdt><w:sdtPr><w:showingPlcHdr/><w:dataBinding w:xpath="/root/title" w:storeItemID="{TITLE_STORE}"/><w:text/></w:sdtPr><w:sdtContent><w:p><w:r><w:t>Click to enter</w:t></w:r></w:p></w:sdtContent></w:sdt>"#
    );
    assert!(text(&body, parts).contains("Click to enter"));
}

#[test]
fn date_control_formats_its_bound_date_and_shows_nothing_without_its_store() {
    let parts = store(
        1,
        TITLE_STORE,
        r#"<root><date>2017-03-02T00:00:00</date></root>"#,
    );
    let body = format!(
        r#"<w:sdt><w:sdtPr><w:dataBinding w:xpath="/root/date" w:storeItemID="{TITLE_STORE}"/><w:date><w:dateFormat w:val="d. M. yyyy"/></w:date></w:sdtPr><w:sdtContent><w:p><w:r><w:t>Stored date</w:t></w:r></w:p></w:sdtContent></w:sdt><w:p><w:sdt><w:sdtPr><w:dataBinding w:xpath="/root/date" w:storeItemID="{MISSING_STORE}"/><w:date><w:dateFormat w:val="yyyy"/></w:date></w:sdtPr><w:sdtContent><w:r><w:t>Stored year</w:t></w:r></w:sdtContent></w:sdt></w:p>"#
    );
    let t = text(&body, parts);
    assert!(t.contains("2. 3. 2017"), "{t:?}");
    assert!(
        !t.contains("Stored date") && !t.contains("Stored year"),
        "{t:?}"
    );
}

#[test]
fn dropdown_shows_the_display_text_of_the_bound_item() {
    let parts = store(
        1,
        TITLE_STORE,
        r#"<f:fields xmlns:f="urn:f"><f:record><f:field ref="sel" item="2"/></f:record></f:fields>"#,
    );
    let body = format!(
        r#"<w:p><w:sdt><w:sdtPr><w:dataBinding w:xpath="/*[name()='f:fields']/*[name()='f:record']/*[name()='f:field' and @ref='sel']/@item" w:storeItemID="{TITLE_STORE}"/><w:dropDownList><w:listItem w:displayText="One" w:value="1"/><w:listItem w:displayText="Two" w:value="2"/></w:dropDownList></w:sdtPr><w:sdtContent><w:r><w:t>One</w:t></w:r></w:sdtContent></w:sdt></w:p>"#
    );
    let t = text(&body, parts);
    assert!(t.contains("Two") && !t.contains("One"), "{t:?}");
}

#[test]
fn cell_control_shows_its_bound_value_in_the_cell() {
    let parts = store(1, TITLE_STORE, r#"<root><title>Cell Value</title></root>"#);
    let body = format!(
        r#"<w:tbl><w:tblPr/><w:tblGrid><w:gridCol w:w="2000"/></w:tblGrid><w:tr><w:sdt><w:sdtPr><w:dataBinding w:xpath="/root/title" w:storeItemID="{TITLE_STORE}"/><w:text/></w:sdtPr><w:sdtContent><w:tc><w:tcPr><w:tcW w:w="2000" w:type="dxa"/></w:tcPr><w:p><w:r><w:t>Stored cell</w:t></w:r></w:p></w:tc></w:sdtContent></w:sdt></w:tr></w:tbl>"#
    );
    let t = text(&body, parts);
    assert!(
        t.contains("Cell Value") && !t.contains("Stored cell"),
        "{t:?}"
    );
}

#[test]
fn multi_line_value_keeps_line_breaks_only_in_a_multi_line_control() {
    let parts = store(1, TITLE_STORE, "<root><text>one\ntwo</text></root>");
    let body = format!(
        r#"<w:sdt><w:sdtPr><w:dataBinding w:xpath="/root/text" w:storeItemID="{TITLE_STORE}"/><w:text w:multiLine="1"/></w:sdtPr><w:sdtContent><w:p><w:r><w:t>x</w:t></w:r></w:p></w:sdtContent></w:sdt><w:sdt><w:sdtPr><w:dataBinding w:xpath="/root/text" w:storeItemID="{TITLE_STORE}"/><w:text/></w:sdtPr><w:sdtContent><w:p><w:r><w:t>y</w:t></w:r></w:p></w:sdtContent></w:sdt>"#
    );
    let doc = quire_formats::open(&docx(&body, parts), "bound.docx").unwrap();
    let paras: Vec<String> = doc
        .body
        .iter()
        .filter_map(|b| match b {
            Block::Para(p) => Some(p.plain_text()),
            _ => None,
        })
        .collect();
    assert_eq!(paras, vec!["one\ntwo".to_owned(), "onetwo".to_owned()]);
}
