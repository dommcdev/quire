use quire_formats::docx;
use quire_model::*;
use std::io::{Cursor, Read, Write};
use std::sync::Arc;

const RELS: &str = "word/_rels/document.xml.rels";

fn source() -> Document {
    let mut doc = Document::default();
    Arc::make_mut(&mut doc.header_footers).push(HeaderFooter {
        kind: HfKind::Header,
        blocks: vec![Block::para(Paragraph::new("Header", Arc::default()))],
    });
    Arc::make_mut(&mut doc.final_section).headers.default = Some(0);
    let bytes = docx::write(&doc).unwrap();
    let mut input = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for i in 0..input.len() {
        let mut part = input.by_index(i).unwrap();
        out.start_file(part.name(), zip::write::SimpleFileOptions::default())
            .unwrap();
        let mut data = Vec::new();
        part.read_to_end(&mut data).unwrap();
        if matches!(part.name(), RELS | "word/document.xml") {
            data = String::from_utf8(data)
                .unwrap()
                .replace("rIdQ", "sourceId")
                .into_bytes();
        }
        out.write_all(&data).unwrap();
    }
    docx::read(&out.finish().unwrap().into_inner()).unwrap()
}

fn saved(doc: &Document) -> docx::Package {
    let bytes = docx::write(doc).unwrap();
    assert!(docx::validate(&bytes)
        .iter()
        .all(|i| i.severity != docx::Severity::Error));
    docx::Package::from_document(&docx::read(&bytes).unwrap()).unwrap()
}

#[test]
fn arbitrary_style_and_header_ids_survive_text_edits() {
    let mut ed = Editor::new(source());
    let original = docx::Package::from_document(&ed.doc).unwrap();
    ed.type_text("Edit");
    let output = saved(&ed.doc);
    assert_eq!(original.raw(RELS).unwrap(), output.raw(RELS).unwrap());
    assert!(
        std::str::from_utf8(output.raw("word/document.xml").unwrap())
            .unwrap()
            .contains("sourceId")
    );
}

#[test]
fn removed_header_is_not_kept_and_new_numbering_gets_an_unused_id() {
    let mut ed = Editor::new(source());
    Arc::make_mut(&mut ed.doc.header_footers).clear();
    Arc::make_mut(&mut ed.doc.final_section).headers.default = None;
    ed.toggle_list(quire_model::numbering::ListKind::Bullet);
    let output = saved(&ed.doc);
    let rels = output.rels_of("word/document.xml");
    assert!(!rels.iter().any(|r| r.ty.ends_with("/header")));
    assert!(rels
        .iter()
        .any(|r| r.target == "styles.xml" && r.id.starts_with("sourceId")));
    assert!(rels
        .iter()
        .any(|r| r.target == "numbering.xml" && !r.id.starts_with("sourceId")));
}
