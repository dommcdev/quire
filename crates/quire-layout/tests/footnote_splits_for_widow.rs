//! A paragraph's last line that doesn't fit below a line with a note doesn't take that line and the
//! note to the next page (widow control) if the note can be split instead. Measured in Word.
use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

/// How many lines of a six-line paragraph, and of the note of its fifth, are on the first page,
/// below a line `over` points taller than leaves room for both.
fn on_first(compat: u8, over: i32, note: &[usize]) -> (usize, usize) {
    let mut d = Document::default();
    Arc::make_mut(&mut d.settings).compat_mode = compat;
    let para = |lines: usize, height: i32| {
        let mut p = Paragraph::new(&vec!["x"; lines].join(&LINE_BREAK.to_string()), Arc::default());
        p.props.line = Some(LineSpacing::Exact(height * 20));
        p.props.space_after = Some(0);
        p.props.widow_control = Some(true);
        p
    };
    let s = &d.final_section;
    let page = (s.page_h - s.margin_top - s.margin_bottom) / 20;
    let mut body = para(6, 10);
    let at = body.text.char_indices().filter(|c| c.1 == 'x').nth(4).unwrap().0 + 1;
    body.insert_object(at, Inline::FootnoteRef(1), &Arc::default());
    let height = 10 * (6 + note.iter().sum::<usize>() as i32);
    d.body = [para(1, page - height + over), body].map(Block::para).to_vec();
    d.footnotes = Arc::new(vec![Note { mark: None, id: 1, blocks: note.iter().map(|&n| Block::para(para(n, 10))).collect() }]);
    let l = Engine::new().layout(&d);
    let lines = |body: bool| l.pages[0].items.iter().map(|i| if let Item::Para(p) = i && (p.story == Story::Body) == body { p.lines.len() } else { 0 }).sum::<usize>();
    (lines(true) - 1, lines(false))
}

#[test]
fn a_note_splits_to_keep_the_last_line() {
    for compat in [11, 14, 15] {
        for (note, least) in [(&[6][..], 3), (&[2, 1], 2)] {
            // (The separator takes some of the room as well.)
            let whole = (-40..0).rev().find(|&over| on_first(compat, over, note) == (6, note.iter().sum())).unwrap();
            for over in whole + 1..=whole + 10 {
                let (body, notes) = on_first(compat, over, note);
                assert!(body == 6 && notes >= least, "{compat} {note:?} {over}: {body} lines, {notes} of the note");
            }
        }
        // One that can't be split takes two lines along.
        let whole = (-40..0).rev().find(|&over| on_first(compat, over, &[3]) == (6, 3)).unwrap();
        assert_eq!(on_first(compat, whole + 1, &[3]), (4, 0), "{compat}");
    }
}
