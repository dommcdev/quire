use quire_formats::docx;
use quire_model::{Document, Editor, Inline, Pos, Story};
use std::sync::Arc;

fn reopen(doc: &Document) -> Document {
    docx::read(&docx::write(doc).unwrap()).unwrap()
}

fn body(doc: &Document) -> String {
    let pkg = docx::Package::from_document(doc).unwrap();
    String::from_utf8(pkg.raw(&pkg.main).unwrap().to_vec()).unwrap()
}

#[test]
fn keep_empty_element_pairs_but_save_picture_attributes() {
    let mut ed = Editor::new(Document::default());
    let media = ed.doc.add_media("png", "image/png", Vec::new().into());
    ed.insert_image(media, 120.0, 60.0);
    let mut ed = Editor::new(reopen(&ed.doc));
    let original = body(&ed.doc);
    assert!(original.contains("></a:blip>"));
    assert_eq!(body(&reopen(&ed.doc)), original);

    let at = Pos::body(&[0], 0);
    assert!(ed.update_image(&at, |im| im.adjust.flip_h = true));
    let mut back = Editor::new(reopen(&ed.doc));
    back.select_object(&at);
    assert!(back.selected_image().unwrap().1.adjust.flip_h);
}

#[test]
fn keep_repeated_namespaces_but_save_same_length_shape_text_edits() {
    let mut ed = Editor::new(Document::default());
    ed.insert_inline(Inline::Shape(Arc::new(docx::text_box(
        "First", 120.0, 60.0,
    ))));
    let mut doc = reopen(&ed.doc);
    let original = body(&doc);
    assert!(original.contains("<a:graphic xmlns:a="));
    assert_eq!(body(&reopen(&doc)), original);

    let p = doc.para_mut(Story::Body, &[0]).unwrap();
    let Inline::Shape(shape) = &mut p.objects[0] else {
        panic!()
    };
    docx::set_shape_text(Arc::make_mut(shape), 0, "Other");
    let back = reopen(&doc);
    let Inline::Shape(shape) = &back.para(Story::Body, &[0]).unwrap().objects[0] else {
        panic!()
    };
    assert_eq!(
        shape.parts[0].text[0].as_para().unwrap().plain_text(),
        "Other"
    );
}

#[test]
fn a_local_namespace_rebinding_is_not_redundant() {
    let mut doc = reopen(&Document::default());
    let original = body(&doc);
    let stale = original.replace("<w:body>", "<w:body xmlns:a=\"urn:other\">");
    assert_ne!(stale, original);
    let parts = &mut Arc::make_mut(&mut doc.preserved).parts;
    parts
        .iter_mut()
        .find(|p| &*p.path == "word/document.xml")
        .unwrap()
        .data = stale.into_bytes().into();
    assert_eq!(body(&reopen(&doc)), original);
}
