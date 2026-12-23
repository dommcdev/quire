//! A line whose note doesn't fit the page moves on with it. Before Word 2013, one that could only
//! move with its whole paragraph stays without its note, if the last paragraph with a note on the
//! page couldn't split either, and the page ends there. Measured in Word.
use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

/// How many body lines are on the first page, with paragraphs of these many lines starting `room`
/// points over the bottom, and notes of 10 and 30 points on these two lines (paragraph, line).
fn on_first(compat: u8, room: i32, shape: &[usize], notes: [(usize, usize); 2], prepare: fn(&mut Paragraph)) -> usize {
    let mut d = Document::default();
    Arc::make_mut(&mut d.settings).compat_mode = compat;
    let para = |lines: usize, height: i32| {
        let mut p = Paragraph::new(&vec!["x"; lines].join(&LINE_BREAK.to_string()), Arc::default());
        p.props.line = Some(LineSpacing::Exact(height * 20));
        p.props.widow_control = Some(false);
        p
    };
    let s = &d.final_section;
    let page = (s.page_h - s.margin_top - s.margin_bottom) / 20;
    let mut paras: Vec<Paragraph> = shape.iter().map(|&n| para(n, 10)).collect();
    for (id, (p, line)) in notes.into_iter().enumerate() {
        let at = paras[p].text.char_indices().filter(|c| c.1 == 'x').nth(line).unwrap().0 + 1;
        paras[p].insert_object(at, Inline::FootnoteRef(id as u32 + 1), &Arc::default());
    }
    paras.iter_mut().for_each(prepare);
    d.body = std::iter::once(para(1, page - room)).chain(paras).map(Block::para).collect();
    d.footnotes = Arc::new([1, 3].iter().enumerate().map(|(i, &n)| Note { mark: None, id: i as u32 + 1, blocks: vec![Block::para(para(1, 10 * n))] }).collect());
    let l = Engine::new().layout(&d);
    let lines = |i: &Item| if let Item::Para(p) = i { if p.story == Story::Body { p.lines.len() } else { 0 } } else { 0 };
    l.pages[0].items.iter().map(lines).sum::<usize>() - 1
}

#[test]
fn a_line_inside_a_paragraph_goes_with_its_note() {
    for compat in [12, 15] {
        assert_eq!(on_first(compat, 75, &[8], [(0, 1), (0, 3)], |_| {}), 3, "{compat}");
    }
}

#[test]
fn a_whole_paragraph_stays_without_its_note_before_word_2013() {
    let one = [1; 8];
    assert_eq!(on_first(15, 75, &one, [(1, 0), (3, 0)], |_| {}), 3);
    // Nothing goes after it on the page.
    assert_eq!(on_first(12, 75, &one, [(1, 0), (3, 0)], |_| {}), 4);
    // The first note's paragraph could have split.
    assert_eq!(on_first(12, 75, &[3, 5], [(0, 1), (1, 0)], |_| {}), 3);
    assert_eq!(on_first(12, 75, &[1, 2, 5], [(0, 0), (2, 0)], |_| {}), 4);
    // Widow control keeps both together, and each paragraph's first lines.
    let widow = |p: &mut Paragraph| p.props.widow_control = Some(true);
    assert_eq!(on_first(12, 75, &[3, 5], [(0, 1), (1, 0)], widow), 5);
}

#[test]
fn paragraphs_kept_together_need_room_for_their_notes() {
    for compat in [12, 15] {
        let keep = |p: &mut Paragraph| p.props.keep_lines = Some(true);
        assert_eq!(on_first(compat, 75, &[1, 3, 4], [(0, 0), (1, 1)], keep), 1, "{compat}");
    }
}
