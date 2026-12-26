use quire_layout::Engine;
use quire_model::*;

fn sample() -> Editor {
    let mut p = Paragraph::new("αβ and one", Default::default());
    p.format_range(0, 4, &|c| c.bold = Some(true));
    p.format_range(0, 2, &|c| c.lang = Some("el".into()));
    p.format_range(9, 12, &|c| c.bold = Some(true));
    let mut q = Paragraph::new(
        "two",
        CharProps {
            bold: Some(true),
            italic: Some(false),
            ..Default::default()
        }
        .into(),
    );
    q.insert_object(3, Inline::FootnoteRef(1), &q.runs[0].props.clone());
    let mut ed = Editor::new(Document {
        body: vec![Block::para(p), Block::para(q)],
        ..Default::default()
    });
    ed.sel = Selection {
        anchor: Pos::body(&[0], 12),
        focus: Pos::body(&[0], 9),
    };
    assert_eq!(ed.select_matching_text(), 3);
    ed
}

#[test]
fn selects_visible_formatting_across_runs_and_paragraphs() {
    let mut ed = sample();
    assert_eq!(ed.selected_text(), "αβ\none\ntwo");
    assert_eq!(ed.selected_blocks().len(), 3);
    let layout = Engine::new().layout(&ed.doc);
    for r in ed.selections() {
        assert!(!layout
            .selection_rects(&ed.doc, r.start(), r.end())
            .is_empty());
    }
    ed.toggle_italic();
    assert_eq!(ed.selections().len(), 3);
    for r in ed.selections() {
        assert_eq!(
            ed.doc
                .para_at(r.start())
                .unwrap()
                .props_at(r.end().off())
                .italic,
            Some(true)
        );
    }
    assert_eq!(
        ed.doc.para(Story::Body, &[0]).unwrap().props_at(6).italic,
        None
    );
    assert!(ed.undo());
    assert_eq!(ed.selections().len(), 3);
    assert!(!ed.can_undo());
    assert!(ed.redo());
    ed.move_to(Pos::body(&[0], 6), false);
    assert_eq!(ed.selections().len(), 1);
}

#[test]
fn replace_backwards_preserves_objects_and_undo() {
    let mut ed = sample();
    ed.type_text("new");
    assert_eq!(ed.doc.para(Story::Body, &[0]).unwrap().text, "new and ");
    assert_eq!(
        ed.doc.para(Story::Body, &[1]).unwrap().text,
        OBJ.to_string()
    );
    assert!(ed.undo());
    assert_eq!(ed.selected_text(), "αβ\none\ntwo");
    ed.backspace(false);
    assert_eq!(ed.doc.para(Story::Body, &[0]).unwrap().text, " and ");
}

#[test]
fn paragraph_commands_visit_each_matched_paragraph_once() {
    let mut ed = sample();
    ed.format_para(|p| p.space_before = Some(p.space_before.unwrap_or(0) + 100));
    for i in 0..2 {
        assert_eq!(
            ed.doc.para(Story::Body, &[i]).unwrap().props.space_before,
            Some(100)
        );
    }
}
