use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

#[test]
fn word_2013_balances_bottom_notes_independently_of_references() {
    let mut d = Document::default();
    let section = Arc::make_mut(&mut d.final_section);
    section.page_w = 12240;
    section.margin_left = 1440;
    section.margin_right = 1440;
    section.columns = 3;
    section.column_space = 360;
    section.column_sep = true;
    d.body = (1..=7)
        .map(|id| {
            let mut p = Paragraph::new("Body", Arc::default());
            p.insert_object(p.len(), Inline::FootnoteRef(id), &Arc::default());
            Block::para(p)
        })
        .collect();
    d.footnotes = Arc::new(
        (1..=7)
            .map(|id| Note {
                id,
                mark: None,
                blocks: vec![Block::para(Paragraph::new("Note", Arc::default()))],
            })
            .collect(),
    );
    // Word: all references at x=72.02; notes 1, 4 and 7 share a baseline
    // at x=72.02, 234.05 and 396.07 pt. Mode 14 keeps a single stack.
    for mode in [14, 15] {
        Arc::make_mut(&mut d.settings).compat_mode = mode;
        let layout = Engine::new().layout(&d);
        assert_eq!(layout.pages.len(), 1);
        let notes: Vec<_> = layout.pages[0]
            .items
            .iter()
            .filter_map(|it| match it {
                Item::Para(p) if matches!(p.story, Story::Footnote(_)) => Some((p.x, p.oy)),
                _ => None,
            })
            .collect();
        assert_eq!(notes.len(), 7);
        for (i, (x, y)) in notes.iter().enumerate() {
            let col = if mode == 15 { i / 3 } else { 0 };
            assert!((x - [72.02, 234.05, 396.07][col]).abs() < 0.1);
            if mode == 15 && i % 3 == 0 {
                assert_eq!(*y, notes[0].1);
            }
        }
    }
}
