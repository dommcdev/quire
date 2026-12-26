use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

#[test]
fn editing_one_item_keeps_inherited_numbering_and_only_shapes_the_edit() {
    let mut doc = Document::default();
    let num_id = Arc::make_mut(&mut doc.numbering).add_list(numbering::ListKind::Numbered);
    let mut style = Style::para("Steps", "Steps");
    style.para.numbering = Some(Some(NumRef { num_id, level: 0 }));
    Arc::make_mut(&mut doc.styles).upsert(style);
    doc.body = (0..4)
        .map(|i| {
            let mut p = Paragraph::new("Step", Arc::default());
            p.props.style = Some("Steps".into());
            if i == 1 {
                p.props.numbering = Some(None);
            }
            Block::para(p)
        })
        .collect();
    let mut editor = Editor::new(doc);
    editor.move_to(Pos::body(&[2], 4), false);
    let mut engine = Engine::new();
    let _ = engine.layout(&editor.doc);
    for letter in [" ", "A", "B"] {
        editor.type_text(letter);
        let layout = engine.layout(&editor.doc);
        assert_eq!(engine.last_shaped, 1);
        let labels: Vec<_> = layout.pages[0]
            .items
            .iter()
            .filter_map(|item| match item {
                Item::Para(p) => Some(p.layout.label.as_ref().map(|(l, _)| l.text.as_ref())),
                _ => None,
            })
            .collect();
        assert_eq!(labels, [Some("1."), None, Some("2."), Some("3.")]);
    }
}
