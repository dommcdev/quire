//! Exact first-page thresholds measured in Word, in twips.
use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

#[test]
fn space_around_the_required_footnote_lines() {
    let mut engine = Engine::new();
    let para = |height, lines| {
        let mut p = Paragraph::new(
            &vec!["x"; lines].join(&LINE_BREAK.to_string()),
            Arc::default(),
        );
        p.props.line = Some(LineSpacing::Exact(height));
        p.props.space_before = Some(0);
        p.props.space_after = Some(0);
        p
    };
    for mode in [11, 14, 15] {
        // Body 320, separator 300, note lines 340. A four-line note can
        // start with one line, two with widow control, or all four with keepLines.
        for (lines, widow, keep, body_after, before, after, need) in [
            (1, false, false, 0, 0, 0, 960),
            (1, false, false, 0, 120, 0, 1080),
            (
                1,
                false,
                false,
                0,
                0,
                120,
                if mode == 15 { 1080 } else { 960 },
            ),
            (4, false, false, 80, 0, 0, 1040),
            (4, true, false, 0, 0, 0, 1300),
            (4, true, true, 80, 0, 0, 2060),
        ] {
            for room in [need - 1, need] {
                let mut d = Document::default();
                Arc::make_mut(&mut d.settings).compat_mode = mode;
                let s = &d.final_section;
                let filler = para(s.page_h - s.margin_top - s.margin_bottom - room, 1);
                let mut body = para(320, 1);
                body.props.space_after = Some(body_after);
                body.insert_object(1, Inline::FootnoteRef(1), &Arc::default());
                d.body = vec![Block::para(filler), Block::para(body)];
                Arc::make_mut(&mut d.footnote_separators)[0] = vec![Block::para(para(300, 1))];
                let mut note = para(340, lines);
                note.props.keep_lines = Some(keep);
                note.props.widow_control = Some(widow);
                note.props.space_before = Some(before);
                note.props.space_after = Some(after);
                d.footnotes = Arc::new(vec![Note {
                    id: 1,
                    mark: None,
                    blocks: vec![Block::para(note)],
                }]);
                let layout = engine.layout(&d);
                let stays = layout.pages[0]
                    .items
                    .iter()
                    .any(|it| matches!(it, Item::Para(p) if p.story == Story::Footnote(1)));
                assert_eq!(stays, room == need, "{mode}: {before}/{after}, {room}");
            }
        }
    }
}
