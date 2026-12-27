use quire_formats::docx;
use quire_model::{
    Block, Document, Editor, HeaderFooter, HfKind, Paragraph, PreservedPart, numbering::ListKind,
};
use std::sync::Arc;

const MAIN: &str = "word/_rels/document.xml.rels";
const HEADER: &str = "word/_rels/header1.xml.rels";
const NS: &str = "http://schemas.openxmlformats.org/package/2006/relationships";
const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

fn original() -> String {
    format!(
        r#"<p:Relationships xmlns:p="{NS}">
  <!-- keep the producer's spelling and order -->
  <p:Relationship Target="styles.xml" TargetMode="Internal" Id="rIdQ1" Type="{REL}/styles"/>
  <p:Relationship Id="rIdQ2" Type="{REL}/settings" Target="settings.xml"></p:Relationship>
  <p:Relationship Id="link" TargetMode="External" Type="{REL}/hyperlink" Target="https://example.org/?a=1&amp;b=2"/>
</p:Relationships>"#
    )
}

fn source(xml: &str) -> Document {
    let mut doc = docx::read(&docx::write(&Document::default()).unwrap()).unwrap();
    let parts = &mut Arc::make_mut(&mut doc.preserved).parts;
    parts.iter_mut().find(|p| &*p.path == MAIN).unwrap().data = xml.as_bytes().into();
    doc
}

fn save(doc: &Document) -> docx::Package {
    let bytes = docx::write(doc).unwrap();
    assert!(
        docx::validate(&bytes)
            .iter()
            .all(|i| i.severity != docx::Severity::Error)
    );
    docx::Package::from_document(&docx::read(&bytes).unwrap()).unwrap()
}

#[test]
fn exact_bytes_survive_reordering_and_a_text_edit() {
    let xml = original();
    let mut editor = Editor::new(source(&xml));
    assert_eq!(&save(&editor.doc).raw(MAIN).unwrap()[..], xml.as_bytes());
    editor.type_text("X");
    assert_eq!(&save(&editor.doc).raw(MAIN).unwrap()[..], xml.as_bytes());
    editor.toggle_list(ListKind::Bullet);
    let saved = save(&editor.doc);
    assert!(
        saved
            .rels_of("word/document.xml")
            .iter()
            .any(|r| r.target == "numbering.xml")
    );
}

#[test]
fn a_changed_binding_with_the_same_count_is_rewritten() {
    for (from, to) in [
        ("rIdQ1", "oldId"),
        ("styles.xml", "./styles.xml"),
        ("Internal", "External"),
        (
            REL,
            "http://purl.oclc.org/ooxml/officeDocument/relationships",
        ),
    ] {
        let xml = original().replacen(from, to, 1);
        let saved = save(&source(&xml));
        let output = std::str::from_utf8(saved.raw(MAIN).unwrap()).unwrap();
        assert!(!output.contains("<!-- keep"), "{to}");
        assert!(output.contains(&format!(
            r#"Id="rIdQ1" Type="{REL}/styles" Target="styles.xml"/>"#
        )));
    }
}

#[test]
fn deleted_or_incomplete_records_do_not_survive() {
    for extra in [
        format!(r#"<p:Relationship Id="unused" Type="{REL}/numbering" Target="numbering.xml"/>"#),
        r#"<p:Relationship Id="missing" Target="unused.xml"/>"#.into(),
    ] {
        let xml = original().replace("</p:Relationships>", &format!("{extra}</p:Relationships>"));
        let saved = save(&source(&xml));
        assert_eq!(saved.rels_of("word/document.xml").len(), 3);
        assert!(
            !std::str::from_utf8(saved.raw(MAIN).unwrap())
                .unwrap()
                .contains("<!-- keep")
        );
    }
}

#[test]
fn header_relationships_are_compared_in_their_own_scope() {
    let mut doc = source(&original());
    Arc::make_mut(&mut doc.header_footers).push(HeaderFooter {
        kind: HfKind::Header,
        blocks: vec![Block::para(Paragraph::new("Header", Arc::default()))],
    });
    Arc::make_mut(&mut doc.final_section).headers.default = Some(0);
    let xml = format!(
        r#"<Relationships xmlns="{NS}"><!--header--><Relationship Id="rIdQ1" Type="{REL}/hyperlink" Target="https://example.org/" TargetMode="External"/></Relationships>"#
    );
    Arc::make_mut(&mut doc.preserved).parts.push(PreservedPart {
        path: HEADER.into(),
        content_type: None,
        data: xml.as_bytes().into(),
    });
    let saved = save(&doc);
    assert_eq!(&saved.raw(HEADER).unwrap()[..], xml.as_bytes());
    assert!(
        saved
            .rels_of("word/document.xml")
            .iter()
            .any(|r| r.target == "header1.xml")
    );
}
