use quire_formats::docx;
use quire_model::{Document, Editor, Inline, Pos, Story};
use std::sync::Arc;

fn reopen(doc: &Document) -> Document {
    quire_formats::open(&docx::write(doc).unwrap(), "a.docx").unwrap()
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

/// Word prints text a little differently depending on its runs and their borders, even unseen ones.
#[test]
fn runs_that_look_alike_stay_apart_through_edits() {
    let run = |border: &str, text: &str| format!(r#"<w:r><w:rPr>{border}</w:rPr><w:t xml:space="preserve">{text}</w:t></w:r>"#);
    let none = r#"<w:bdr w:val="none" w:sz="0" w:space="0" w:color="auto" w:frame="1"/>"#;
    let runs = [run(none, "some "), run(none, "wrds"), run(r#"<w:bdr w:val="nil"/>"#, " here"), run("", " and"), run("", " there")];
    let xml = format!("<w:p>{}</w:p>", runs.join(r#"<w:proofErr w:type="spellStart"/>"#));
    let mut e = Editor::new(crate::revision_ids::read(&xml));
    e.sel = quire_model::Selection::caret(Pos::body(&[0], 7));
    e.type_text("o");
    e.backspace(false);
    e.enter();
    e.backspace(false);
    let saved = body(&reopen(&e.doc));
    let texts: Vec<_> = saved.split("<w:t xml:space=\"preserve\">").skip(1).map(|t| t.split_once('<').unwrap().0).collect();
    assert_eq!(texts, ["some ", "wrds", " here", " and", " there"]);
    assert_eq!((saved.matches(none).count(), saved.matches("w:val=\"nil\"").count()), (2, 1));
}
