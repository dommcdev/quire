//! Footnote separators read from another format (`.doc`) survive saving as DOCX.
use std::sync::Arc;

use quire_formats::docx;
use quire_model::*;

#[test]
fn separators_without_a_source_part_keep_their_formatting() {
    let mut p = Paragraph::new("Body", Arc::default());
    p.insert_object(4, Inline::FootnoteRef(1), &Arc::default());
    let note = Note { id: 1, mark: None, blocks: vec![Block::para(Paragraph::new("Note", Arc::default()))] };
    let mut d = Document { body: vec![Block::para(p)], footnotes: Arc::new(vec![note]), ..Default::default() };
    let Block::Para(sep) = &mut Arc::make_mut(&mut d.footnote_separators)[0][0] else { unreachable!() };
    Arc::make_mut(sep).props.space_after = Some(200);
    let back = docx::read(&docx::write(&d).unwrap()).unwrap();
    let after = |i: usize| match &back.footnote_separators[i][0] {
        Block::Para(p) => (p.props.space_after, p.objects.len()),
        _ => panic!(),
    };
    assert_eq!((after(0), after(1)), ((Some(200), 1), (Some(0), 1)));
}

fn reading_docx(settings: &str) -> Document {
    reading_docx_ids(settings, -1, 0)
}

fn reading_docx_ids(settings: &str, sep: i32, cont: i32) -> Document {
    use std::io::{Cursor, Write};
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let footnotes = format!(
        r#"<w:footnotes xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:footnote w:type="separator" w:id="{sep}"><w:p><w:pPr><w:spacing w:after="90" w:line="200" w:lineRule="exact"/></w:pPr><w:r><w:separator/></w:r></w:p></w:footnote><w:footnote w:type="continuationSeparator" w:id="{cont}"><w:p><w:pPr><w:spacing w:line="400" w:lineRule="exact"/></w:pPr><w:r><w:continuationSeparator/></w:r></w:p></w:footnote><w:footnote w:id="1"><w:p><w:r><w:t>N</w:t></w:r></w:p></w:footnote></w:footnotes>"#
    );
    let parts = [
        ("_rels/.rels", r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#.to_owned()),
        ("word/document.xml", r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p><w:r><w:footnoteReference w:id="1"/></w:r></w:p></w:body></w:document>"#.to_owned()),
        ("word/_rels/document.xml.rels", r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/footnotes" Target="footnotes.xml"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/settings" Target="settings.xml"/></Relationships>"#.to_owned()),
        ("word/footnotes.xml", footnotes),
        ("word/settings.xml", settings.to_owned()),
    ];
    for (name, xml) in parts {
        zip.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(xml.as_bytes()).unwrap();
    }
    quire_formats::docx::read(&zip.finish().unwrap().into_inner()).unwrap()
}

#[test]
fn only_a_separator_listed_in_settings_is_used() {
    let line = |d: &Document, i: usize| match &d.footnote_separators[i][0] {
        Block::Para(p) => p.props.line,
        _ => panic!(),
    };
    let listed = reading_docx(r#"<w:settings xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:footnotePr><w:footnote w:id="-1"/><w:footnote w:id="0"/></w:footnotePr></w:settings>"#);
    assert_eq!(line(&listed, 0), Some(LineSpacing::Exact(200)));
    let empty = reading_docx(r#"<w:settings xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:footnotePr/></w:settings>"#);
    assert_eq!(line(&empty, 0), Some(LineSpacing::Multiple(1.0)));
    let unlisted = reading_docx(r#"<w:settings xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"/>"#);
    assert_eq!(line(&unlisted, 0), Some(LineSpacing::Multiple(1.0)));
    // Word matches the settings list against each separator note's own w:id, not -1/0.
    let ids01 = r#"<w:settings xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:footnotePr><w:footnote w:id="0"/><w:footnote w:id="1"/></w:footnotePr></w:settings>"#;
    let both = reading_docx_ids(ids01, 0, 1);
    assert_eq!((line(&both, 0), line(&both, 1)), (Some(LineSpacing::Exact(200)), Some(LineSpacing::Exact(400))));
    let only0 = reading_docx_ids(r#"<w:settings xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:footnotePr><w:footnote w:id="0"/></w:footnotePr></w:settings>"#, 0, 1);
    assert_eq!((line(&only0, 0), line(&only0, 1)), (Some(LineSpacing::Exact(200)), Some(LineSpacing::Multiple(1.0))));
    let only1 = reading_docx_ids(r#"<w:settings xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:footnotePr><w:footnote w:id="1"/></w:footnotePr></w:settings>"#, 0, 1);
    assert_eq!((line(&only1, 0), line(&only1, 1)), (Some(LineSpacing::Multiple(1.0)), Some(LineSpacing::Exact(400))));
}
