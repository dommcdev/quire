use quire_formats::docx;
use quire_model::*;
use std::collections::HashSet;
use std::sync::Arc;

fn shape() -> Inline {
    Inline::Shape(Arc::new(docx::preset_shape(
        "rect", "", 36., 18., None, None, 1.,
    )))
}

fn ids(doc: &Document) -> Vec<u32> {
    let pkg = docx::Package::from_document(doc).unwrap();
    let xml = std::str::from_utf8(pkg.raw("word/document.xml").unwrap()).unwrap();
    xml.split("<wp:docPr id=\"")
        .skip(1)
        .map(|s| s.split('"').next().unwrap().parse().unwrap())
        .collect()
}

#[test]
fn each_inserted_shape_box_and_chart_has_its_own_id() {
    let mut ed = Editor::new(Document::default());
    for drawing in [
        shape(),
        Inline::Shape(Arc::new(docx::text_box("Box", 54., 24.))),
        Inline::Shape(Arc::new(docx::chart_drawing(
            "bar",
            "Sales",
            &["Q1".into()],
            &[("A".into(), vec![1.])],
            120.,
            80.,
        ))),
    ] {
        ed.insert_inline(drawing.clone());
        ed.insert_inline(drawing);
    }
    let saved = docx::write(&ed.doc).unwrap();
    assert!(
        !docx::validate(&saved)
            .iter()
            .any(|issue| issue.kind == "dup-docpr-id")
    );
    let first = ids(&docx::read(&saved).unwrap());
    assert_eq!(first.iter().collect::<HashSet<_>>().len(), 6);
    assert_eq!(
        first,
        ids(&docx::read(&docx::write(&ed.doc).unwrap()).unwrap())
    );
}

#[test]
fn insertion_before_existing_drawings_reserves_their_ids() {
    let mut ed = Editor::new(Document::default());
    ed.insert_inline(shape());
    ed.insert_inline(shape());
    let original = docx::read(&docx::write(&ed.doc).unwrap()).unwrap();
    let old = ids(&original);
    let mut edit = Editor::new(original);
    edit.move_to(Pos::body(&[0], 0), false);
    edit.insert_inline(shape());
    let saved = docx::write(&edit.doc).unwrap();
    let new = ids(&docx::read(&saved).unwrap());
    assert_eq!(&new[1..], old);
    assert!(!old.contains(&new[0]));
}

#[test]
fn an_existing_duplicate_is_not_renumbered() {
    let mut ed = Editor::new(Document::default());
    ed.insert_inline(shape());
    let old = docx::read(&docx::write(&ed.doc).unwrap()).unwrap();
    let id = ids(&old)[0];
    let existing = old.para(Story::Body, &[0]).unwrap().objects[0].clone();
    ed = Editor::new(old);
    ed.insert_inline(existing);
    let reopened = docx::read(&docx::write(&ed.doc).unwrap()).unwrap();
    let mut edit = Editor::new(reopened);
    edit.move_to(Pos::body(&[0], 0), false);
    edit.insert_inline(shape());
    let saved = docx::write(&edit.doc).unwrap();
    let new = ids(&docx::read(&saved).unwrap());
    assert_eq!(&new[1..], &[id, id]);
    assert_ne!(new[0], id);
}
