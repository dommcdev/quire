use quire_formats::docx;
use quire_model::*;
use std::sync::Arc;

fn original() -> Document {
    let mut doc = Document::default();
    for kind in [HfKind::Header, HfKind::Footer] {
        Arc::make_mut(&mut doc.header_footers).push(HeaderFooter {
            kind,
            blocks: vec![Block::para(Paragraph::new("Original", Arc::default()))],
        });
    }
    let section = Arc::make_mut(&mut doc.final_section);
    section.headers.default = Some(0);
    section.footers.default = Some(1);
    let mut source = docx::read(&docx::write(&doc).unwrap()).unwrap();
    for part in &mut Arc::make_mut(&mut source.preserved).parts {
        if part.path.starts_with("word/header") || part.path.starts_with("word/footer") {
            let xml = std::str::from_utf8(part.data.bytes()).unwrap();
            part.data = xml
                .replace("<w:p>", "<!-- retained -->\n<w:p>")
                .into_bytes()
                .into();
        }
    }
    source
}

fn story(doc: &Document, index: usize) -> Vec<u8> {
    let pkg = docx::Package::from_document(doc).unwrap();
    pkg.raw(&doc.preserved.hf_paths[index]).unwrap().to_vec()
}

fn reopen(doc: &Document) -> Document {
    let bytes = docx::write(doc).unwrap();
    assert!(docx::validate(&bytes)
        .iter()
        .all(|i| i.severity != docx::Severity::Error));
    docx::read(&bytes).unwrap()
}

#[test]
fn body_edits_keep_both_stories_verbatim() {
    let doc = original();
    let mut editor = Editor::new(doc.clone());
    editor.type_text("Body");
    let saved = reopen(&editor.doc);
    for i in 0..2 {
        assert!(String::from_utf8(story(&doc, i))
            .unwrap()
            .contains("<!-- retained -->"));
        assert_eq!(story(&saved, i), story(&doc, i));
    }
}

#[test]
fn editing_one_story_keeps_the_other_and_undo_restores_both() {
    for i in 0..2 {
        let doc = original();
        let mut editor = Editor::new(doc.clone());
        editor.move_to(
            Pos::new(Story::HeaderFooter(i as u32), Path::from_slice(&[0]), 0),
            false,
        );
        editor.type_text("New ");
        let saved = reopen(&editor.doc);
        assert_eq!(
            &*saved.header_footers[i].blocks[0].as_para().unwrap().text,
            "New Original"
        );
        assert_eq!(story(&saved, 1 - i), story(&doc, 1 - i));
        editor.undo();
        assert_eq!(story(&reopen(&editor.doc), i), story(&doc, i));
    }
}
