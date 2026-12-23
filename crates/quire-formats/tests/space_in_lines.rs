//! Space in lines, how letters line up, chapters in page numbers and the settings for lines in
//! tables survive saving.
use quire_model::{Block, Document, Pos, TextAlignment};
use std::io::{Cursor, Write};

const PPR: &str = r#"<w:spacing w:before="100" w:beforeLines="50" w:afterLines="25"/><w:textAlignment w:val="center"/>"#;

fn open() -> Document {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let document = format!(
        r#"<w:document><w:body><w:p><w:pPr>{PPR}</w:pPr><w:r><w:t>Text</w:t></w:r></w:p>
        <w:sectPr><w:pgNumType w:chapStyle="2" w:chapSep="emDash"/><w:docGrid w:type="lines" w:linePitch="400"/></w:sectPr></w:body></w:document>"#
    );
    let settings = "<w:settings><w:compat><w:adjustLineHeightInTable/></w:compat></w:settings>";
    let rels = r#"<Relationships><Relationship Id="s" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/settings" Target="settings.xml"/></Relationships>"#;
    let types = r#"<Types><Default Extension="xml" ContentType="application/xml"/></Types>"#;
    for (name, xml) in [("[Content_Types].xml", types), ("word/document.xml", &document), ("word/settings.xml", settings), ("word/_rels/document.xml.rels", rels)] {
        zip.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(xml.as_bytes()).unwrap();
    }
    quire_formats::open(&zip.finish().unwrap().into_inner(), "a.docx").unwrap()
}

fn check(d: &Document) {
    let Block::Para(p) = &d.body[0] else { panic!() };
    assert_eq!((p.props.space_before, p.props.before_lines, p.props.after_lines), (Some(100), Some(50), Some(25)));
    assert_eq!(p.props.text_alignment, Some(TextAlignment::Center));
    assert_eq!(d.final_section.page_num_chapter, Some((2, '—')));
    assert!(d.settings.grid_in_tables);
}

#[test]
fn it_is_read_and_saved() {
    let d = open();
    check(&d);
    let saved = quire_formats::docx::write(&d).unwrap();
    check(&quire_formats::open(&saved, "a.docx").unwrap());
}

#[test]
fn setting_space_turns_off_that_in_lines() {
    let mut d = open();
    let at = Pos::body(&[0], 0);
    d.format_paras(&at, &at, &|p| p.space_before = Some(240));
    let Block::Para(p) = &d.body[0] else { panic!() };
    assert_eq!((p.props.space_before, p.props.before_lines, p.props.after_lines), (Some(240), Some(0), Some(25)));
}
