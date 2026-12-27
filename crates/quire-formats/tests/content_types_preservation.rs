use quire_formats::docx;
use quire_model::{Document, Editor, Media};
use std::sync::Arc;

const TYPES: &str = "[Content_Types].xml";

fn manifest(doc: &Document) -> String {
    let pkg = docx::Package::from_document(doc).unwrap();
    String::from_utf8(pkg.raw(TYPES).unwrap().to_vec()).unwrap()
}

fn source() -> Document {
    let mut doc = docx::read(&docx::write(&Document::default()).unwrap()).unwrap();
    let xml = manifest(&doc).replace(
        r#"<Default Extension="png" ContentType="image/png"/>"#,
        "\n<!-- no pictures -->\n",
    );
    let parts = &mut Arc::make_mut(&mut doc.preserved).parts;
    parts.iter_mut().find(|p| &*p.path == TYPES).unwrap().data = xml.into_bytes().into();
    doc
}

fn save(doc: &Document) -> String {
    let bytes = docx::write(doc).unwrap();
    assert!(
        docx::validate(&bytes)
            .iter()
            .all(|i| i.severity != docx::Severity::Error)
    );
    manifest(&docx::read(&bytes).unwrap())
}

#[test]
fn untouched_and_text_only_saves_retain_exact_manifest_bytes() {
    let doc = source();
    let original = manifest(&doc);
    assert!(original.contains("<!-- no pictures -->"));
    assert_eq!(save(&doc), original);
    let mut ed = Editor::new(doc);
    ed.type_text("X");
    assert_eq!(save(&ed.doc), original);
}

#[test]
fn newly_required_defaults_and_overrides_are_written() {
    let mut doc = source();
    Arc::make_mut(&mut doc.media).push(Media {
        name: "picture.png".into(),
        mime: "image/png".into(),
        data: vec![1, 2, 3].into(),
    });
    assert!(save(&doc).contains(r#"Extension="png" ContentType="image/png""#));
    let mut ed = Editor::new(source());
    ed.type_text("A");
    ed.toggle_list(quire_model::numbering::ListKind::Bullet);
    assert!(save(&ed.doc).contains(r#"PartName="/word/numbering.xml""#));
}

#[test]
fn stale_override_is_removed() {
    let mut doc = source();
    let xml = manifest(&doc).replace(
        "</Types>",
        r#"<Override PartName="/lost.xml" ContentType="application/xml"/></Types>"#,
    );
    let parts = &mut Arc::make_mut(&mut doc.preserved).parts;
    parts.iter_mut().find(|p| &*p.path == TYPES).unwrap().data = xml.into_bytes().into();
    assert!(!save(&doc).contains("lost.xml"));
}
