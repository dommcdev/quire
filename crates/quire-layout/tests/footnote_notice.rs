//! The notice that footnotes go on on the next page, the size of their marks, and notes whose
//! references are deleted (measured in Word).
use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

const BOTTOM: f32 = 280.0;

fn sized(size: u16) -> Arc<CharProps> {
    Arc::new(CharProps { size: Some(size), ..Default::default() })
}

fn para(text: &str, size: u16) -> Paragraph {
    let mut p = Paragraph::new(text, sized(size));
    p.mark = sized(size);
    p
}

/// A page 200pt high with a note of `lines` 10pt paragraphs and a 30pt notice, in Word's `mode`.
fn doc(mode: u8, lines: usize, notice: bool) -> Document {
    let mut body = para("Body", 20);
    body.insert_object(4, Inline::FootnoteRef(1), &sized(20));
    let note = Note { id: 1, mark: None, blocks: (0..lines).map(|_| Block::para(para("Note", 20))).collect() };
    let mut d = Document { body: vec![Block::para(body)], footnotes: Arc::new(vec![note]), ..Default::default() };
    if notice {
        d.footnote_notice = Arc::new(vec![Block::para(para("Notice", 60))]);
    }
    Arc::make_mut(&mut d.settings).compat_mode = mode as _;
    let st = Arc::make_mut(&mut d.styles);
    st.default_chars.fonts = Fonts::all("Liberation Serif");
    st.default_para.line = Some(LineSpacing::Multiple(1.0));
    (st.default_para.space_before, st.default_para.space_after) = (Some(0), Some(0));
    d.styles_changed();
    let s = Arc::make_mut(&mut d.final_section);
    (s.page_w, s.page_h) = (12240, 7200);
    (s.margin_top, s.margin_bottom, s.margin_left, s.margin_right) = (1600, 1600, 1440, 1440);
    d
}

/// The bottom of the note's last line on each page, and how many lines tall the notice is there.
fn pages(d: &Document) -> Vec<(f32, usize)> {
    let l = Engine::new().layout(d);
    let paras = |i: usize, id: u32| l.pages[i].items.iter().filter_map(move |it| match it {
        Item::Para(p) if p.story == Story::Footnote(id) => Some(p),
        _ => None,
    }).collect::<Vec<_>>();
    (0..l.pages.len()).map(|i| {
        let end = paras(i, 1).last().map_or(0.0, |p| p.top() + p.layout.lines[p.lines.start as usize..p.lines.end as usize].iter().map(|l| l.height).sum::<f32>());
        (end, paras(i, u32::MAX).len())
    }).collect()
}

fn near(a: &[(f32, usize)], b: &[(f32, usize)]) {
    assert!(a.len() == b.len() && a.iter().zip(b).all(|(a, b)| (a.0 - b.0).abs() < 0.2 && a.1 == b.1), "{a:?} is not {b:?}");
}

/// The notice's height: a 30pt line.
const H: f32 = 34.5;

#[test]
fn notes_that_end_on_the_page_keep_room_for_it_before_word_2013() {
    near(&pages(&doc(14, 1, false)), &[(BOTTOM, 0)]);
    near(&pages(&doc(14, 1, true)), &[(BOTTOM - H, 0)]);
    near(&pages(&doc(15, 1, true)), &[(BOTTOM, 0)]);
}

#[test]
fn it_is_shown_where_notes_go_on() {
    near(&pages(&doc(15, 25, true)), &[(BOTTOM - H, 1), (BOTTOM, 0)]);
    near(&pages(&doc(14, 20, true)), &[(BOTTOM - H, 1), (BOTTOM - H, 0)]);
    near(&pages(&doc(15, 20, false)), &[(BOTTOM, 0), (BOTTOM, 0)]);
}

#[test]
fn footnote_marks_size_their_line_like_other_raised_text() {
    let height = |size: u16| {
        let mut p = para("Body", 20);
        let mark = CharProps { size: Some(size), vert_align: Some(VertAlign::Super), ..Default::default() };
        p.insert_object(4, Inline::FootnoteRef(1), &Arc::new(mark));
        let mut d = doc(15, 1, false);
        d.body = vec![Block::para(p)];
        let l = Engine::new().layout(&d);
        let Item::Para(p) = &l.pages[0].items[0] else { panic!() };
        p.layout.lines[0].height
    };
    assert!((height(20) - 11.5).abs() < 0.1, "{}", height(20));
    assert!((height(40) - 23.0).abs() < 0.1, "{}", height(40));
}

#[test]
fn an_accepted_deletion_takes_the_notes_it_referred_to() {
    let mut d = doc(15, 1, false);
    let mut p = para("Body", 20);
    p.insert_object(4, Inline::EndnoteRef(2), &sized(20));
    let deleted = Revision { kind: RevKind::Delete, id: 1, author: "A".into(), date: None };
    p.insert_object(4, Inline::EndnoteRef(1), &Arc::new(CharProps { rev: Some(Arc::new(deleted)), ..Default::default() }));
    d.body = vec![Block::para(p)];
    d.endnotes = Arc::new((1..=2).map(|id| Note { id, mark: None, blocks: vec![Block::para(para("End", 20))] }).collect());
    d.resolve_changes(None, true);
    assert_eq!(d.endnotes.iter().map(|n| n.id).collect::<Vec<_>>(), [2]);
}
