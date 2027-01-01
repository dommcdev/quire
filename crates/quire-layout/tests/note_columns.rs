//! From Word 2013, footnotes in columns have one area under all the columns, the
//! notes balanced across its columns, under one separator at the first column
//! (measured in 20 Word prints, two and three columns, 1 January 2027).

use std::sync::Arc;

use quire_layout::{Engine, Item};
use quire_model::*;

#[test]
fn column_notes_balance_across_one_area() {
    let style = Arc::new(CharProps {
        fonts: Fonts::all("Arial"),
        size: Some(20),
        ..Default::default()
    });
    let para = |text: &str, note: Option<u32>| {
        let mut p = Paragraph::new(text, style.clone());
        p.props.space_before = Some(0);
        p.props.space_after = Some(0);
        p.props.line = Some(LineSpacing::Exact(300));
        if let Some(id) = note {
            p.insert_object(p.len(), Inline::FootnoteRef(id), &style);
        }
        Block::para(p)
    };
    // One note of seven exact lines: balanced across two columns it splits
    // four lines and three, the earlier column the taller, as Word's does.
    let note = (0..7)
        .map(|_| para("note", None))
        .collect::<Vec<_>>();
    let mut doc = Document {
        body: vec![para("body", Some(1))],
        footnotes: Arc::new(vec![Note { id: 1, mark: None, blocks: note }]),
        ..Default::default()
    };
    Arc::make_mut(&mut doc.settings).compat_mode = 15;
    let section = Arc::make_mut(&mut doc.final_section);
    section.columns = 2;
    section.column_space = 720;
    let layout = Engine::new().layout(&doc);
    assert_eq!(layout.pages.len(), 1);
    let notes: Vec<_> = layout.pages[0]
        .items
        .iter()
        .filter_map(|item| match item {
            Item::Para(pp) if pp.story == Story::Footnote(1) => Some(pp),
            _ => None,
        })
        .collect();
    // Four lines in the first column, three in the second, both starting at
    // the same height at the foot of the page.
    assert_eq!(notes.len(), 7);
    assert!(notes[..4].iter().all(|pp| pp.x == 72.0));
    assert!(notes[4..].iter().all(|pp| pp.x == 324.0));
    assert_eq!(notes[0].oy, notes[4].oy);
    assert!(notes[0].oy > 600.0, "{}", notes[0].oy);
    // One separator line, at the first column.
    let seps: Vec<_> = layout.pages[0]
        .items
        .iter()
        .filter(|item| matches!(item, Item::Line { grid: true, .. }))
        .collect();
    assert_eq!(seps.len(), 1, "{seps:?}");
}
