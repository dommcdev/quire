//! Before Word 2013 a column has the notes referred to in it below it, as wide as it is, and what they
//! have left goes on in the next column (measured in Word).
use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

#[test]
fn a_note_is_below_the_column_that_refers_to_it() {
    let line = |text: &str| {
        let mut p = Paragraph::new(text, Arc::new(CharProps { size: Some(24), ..Default::default() }));
        (p.props.line, p.props.space_after) = (Some(LineSpacing::Exact(240)), Some(0));
        p
    };
    // (x, lines) of the note on each page, referred to from body line `at`; a column has 13 lines.
    let notes = |at: usize| {
        let mut d = Document { body: (0..40).map(|_| Block::para(line("x"))).collect(), ..Default::default() };
        let mut p = line("x");
        p.insert_object(1, Inline::FootnoteRef(1), &Arc::default());
        d.body[at] = Block::para(p);
        d.footnotes = Arc::new(vec![Note { id: 1, mark: None, blocks: (0..8).map(|_| Block::para(line("note"))).collect() }]);
        Arc::make_mut(&mut d.settings).compat_mode = 11;
        let s = Arc::make_mut(&mut d.final_section);
        (s.page_w, s.page_h, s.margin_top, s.margin_bottom, s.margin_left, s.margin_right) = (12240, 6000, 1440, 1440, 1440, 1440);
        (s.columns, s.column_space) = (2, 720);
        let l = Engine::new().layout(&d);
        let on = |p: &quire_layout::Page| {
            let xs: Vec<i32> = p.items.iter().filter_map(|i| if let Item::Para(p) = i { matches!(p.story, Story::Footnote(_)).then_some(p.x as i32) } else { None }).collect();
            (xs.first().copied(), xs.len())
        };
        l.pages[..2].iter().map(on).collect::<Vec<_>>()
    };
    assert_eq!(notes(0), [(Some(72), 8), (None, 0)]);
    let second = notes(15);
    assert_eq!((second[0].0, second[1].0), (Some(324), if second[0].1 < 8 { Some(72) } else { None }));
    assert_eq!(second[0].1 + second[1].1, 8);
}
