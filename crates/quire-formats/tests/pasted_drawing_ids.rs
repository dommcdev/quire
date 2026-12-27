use quire_formats::docx;
use quire_model::*;
use std::sync::Arc;

fn reopen(doc: &Document) -> Document {
    let bytes = docx::write(doc).unwrap();
    assert!(!docx::validate(&bytes)
        .iter()
        .any(|i| i.kind == "dup-docpr-id"));
    docx::read(&bytes).unwrap()
}

fn ids(doc: &Document) -> Vec<u32> {
    let pkg = docx::Package::from_document(doc).unwrap();
    let xml = std::str::from_utf8(pkg.raw("word/document.xml").unwrap()).unwrap();
    xml.split("<wp:docPr ")
        .skip(1)
        .map(|tag| {
            tag.split_once("id=\"")
                .unwrap()
                .1
                .split('"')
                .next()
                .unwrap()
                .parse()
                .unwrap()
        })
        .collect()
}

fn select_first(ed: &mut Editor) {
    ed.sel = Selection {
        anchor: Pos::body(&[0], 0),
        focus: Pos::body(&[0], OBJ.len_utf8()),
    };
}

fn imported_box() -> Editor {
    let mut ed = Editor::new(Document::default());
    let mut shape = docx::text_box("Label", 80., 24.);
    shape.source_xml = shape
        .source_xml
        .replace(NEW_DOC_PR, r#"<wp:docPr descr="kept" id="73""#)
        .into();
    ed.insert_inline(Inline::Shape(Arc::new(shape)));
    ed.type_text("after");
    Editor::new(reopen(&ed.doc))
}

#[test]
fn paste_on_both_sides_keeps_the_middle_original_and_undo() {
    let mut ed = imported_box();
    let original = ed.doc.para(Story::Body, &[0]).unwrap().objects[0].clone();
    select_first(&mut ed);
    let blocks = ed.selected_blocks();
    ed.move_to(Pos::body(&[0], 0), false);
    ed.paste_blocks(blocks.clone());
    ed.move_to(Pos::body(&[0], 2 * OBJ.len_utf8()), false);
    ed.paste_blocks(blocks);
    let result = reopen(&ed.doc);
    let all = ids(&result);
    assert_eq!(all.len(), 3);
    assert_eq!(all[1], 73);
    let objects = &result.para(Story::Body, &[0]).unwrap().objects;
    let (Inline::Shape(saved), Inline::Shape(source)) = (&objects[1], &original) else {
        panic!("original shape missing")
    };
    assert_eq!(saved.source_xml, source.source_xml);
    for obj in objects {
        let Inline::Shape(s) = obj else { panic!() };
        assert!(s.source_xml.contains(r#"descr="kept""#));
    }
    assert!(ed.undo());
    assert!(ed.undo());
    assert_eq!(ids(&reopen(&ed.doc)), [73]);
    assert!(ed.redo());
    assert!(ed.redo());
    assert_eq!(ids(&reopen(&ed.doc)), all);
}

#[test]
fn moving_a_drawing_keeps_its_id() {
    let mut ed = imported_box();
    select_first(&mut ed);
    assert!(ed.move_selection(Pos::body(&[0], OBJ.len_utf8() + 5)));
    assert_eq!(ids(&reopen(&ed.doc)), [73]);
}

#[test]
fn pasted_picture_keeps_the_same_media_relationship() {
    let mut ed = Editor::new(Document::default());
    let media = ed.doc.add_media("png", "image/png", vec![0; 4].into());
    ed.insert_image(media, 48., 32.);
    let mut ed = Editor::new(reopen(&ed.doc));
    let old = ids(&ed.doc);
    let pkg = docx::Package::from_document(&ed.doc).unwrap();
    select_first(&mut ed);
    let blocks = ed.selected_blocks();
    ed.move_to(Pos::body(&[0], 0), false);
    ed.paste_blocks(blocks);
    let result = reopen(&ed.doc);
    let new = ids(&result);
    assert_eq!(new.len(), 2);
    assert_eq!(new[1], old[0]);
    let saved = docx::Package::from_document(&result).unwrap();
    for (path, data) in pkg.parts {
        if path != "word/document.xml" {
            assert_eq!(saved.raw(&path).unwrap(), &data, "{path}");
        }
    }
}
