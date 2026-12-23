//! A list number's highlight, shading and border reach from the number to the text; a strike does
//! when the text is struck too (measured in Word).

use std::sync::Arc;

use quire_layout::*;
use quire_model::numbering::*;
use quire_model::*;

const YELLOW: Rgb = Rgb(0xFFFF00);
const CYAN: Rgb = Rgb(0x00FFFF);

/// "1." hanging 36pt before the text at 72pt, in 12pt Arial.
fn numbered(level: CharProps, mark: CharProps, run: CharProps, edit: impl Fn(&mut Level)) -> ParaLayout {
    let base = |c: CharProps| CharProps { fonts: Fonts::all("Arial"), size: Some(24), ..c };
    let mut doc = Document::default();
    let mut lv = Level::new(0, NumFormat::Decimal, "%1.", 1440, 720);
    lv.chars = level;
    edit(&mut lv);
    let numbering = Arc::make_mut(&mut doc.numbering);
    numbering.abstracts.push(AbstractNum { id: 0, levels: vec![lv], multi_level_type: None, style_link: None, num_style_link: None, source_xml: None });
    numbering.nums.push(Num { id: 1, abstract_id: 0, overrides: Vec::new() });
    let mut p = Paragraph::new("text", Arc::new(base(run)));
    p.mark = Arc::new(base(mark));
    p.props.numbering = Some(Some(NumRef { num_id: 1, level: 0 }));
    doc.body = vec![Block::para(p)];
    let l = Engine::new().layout(&doc);
    let Some(Item::Para(pp)) = l.pages[0].items.iter().find(|i| matches!(i, Item::Para(_))) else { panic!("no text") };
    (*pp.layout).clone()
}

fn plain() -> CharProps {
    CharProps::default()
}

fn highlight(c: Rgb) -> CharProps {
    CharProps { highlight: Some(Highlight::Rgb(c)), ..plain() }
}

fn shaded(c: Rgb) -> CharProps {
    CharProps { shading: Some(c), ..plain() }
}

fn struck() -> CharProps {
    CharProps { strike: Some(true), ..plain() }
}

#[test]
fn shading_reaches_the_text() {
    let l = numbered(shaded(YELLOW), plain(), plain(), |_| {});
    let (x, y, w, h) = label_box(&l).unwrap();
    assert_eq!((x, x + w), (36.0, 72.0));
    assert!((-y - 11.0).abs() < 0.6 && (h - 13.8).abs() < 0.6, "{y} {h}");
    let l = numbered(shaded(YELLOW), plain(), plain(), |lv| lv.suffix = Suffix::Nothing);
    assert_eq!(label_box(&l).unwrap().2, l.label.unwrap().0.width);
}

#[test]
fn the_marks_highlight_counts_but_not_its_shading() {
    let color = |level, mark| numbered(level, mark, plain(), |_| {}).label.unwrap().0.style.highlight;
    assert_eq!(color(plain(), highlight(CYAN)), Some(CYAN));
    assert_eq!(color(plain(), shaded(CYAN)), None);
    assert_eq!(color(shaded(YELLOW), highlight(CYAN)), Some(CYAN));
    assert_eq!(color(highlight(YELLOW), highlight(CYAN)), Some(YELLOW));
}

#[test]
fn a_strike_joins_the_texts() {
    let l = numbered(struck(), plain(), plain(), |_| {});
    assert_eq!(label_strike(&l), Some((36.0, l.label.as_ref().unwrap().0.width)));
    let l = numbered(struck(), plain(), struck(), |_| {});
    assert_eq!(label_strike(&l), Some((36.0, 36.0)));
}

#[test]
fn a_border_goes_around_the_number_and_the_same_one_on() {
    let boxed = || CharProps { border: Some(Border { style: BorderStyle::Single, size: 4, space: 8, color: Color::Rgb(CYAN) }), ..plain() };
    let l = numbered(boxed(), plain(), plain(), |_| {});
    // The number moves over by the border's room; the text stays at its tab.
    assert_eq!((l.label.as_ref().unwrap().1, l.frags[0].x), (44.5, 72.0));
    let boxes = char_border_boxes(&l, 0);
    assert_eq!(boxes.len(), 1);
    assert_eq!((boxes[0].0, boxes[0].0 + boxes[0].1), (36.5, 71.5));
    let l = numbered(boxed(), plain(), boxed(), |_| {});
    assert_eq!((l.frags[0].x, char_border_boxes(&l, 0).len()), (72.0, 1));
}

#[test]
fn a_hidden_number_keeps_its_tab() {
    let l = numbered(CharProps { hidden: Some(true), size: Some(96), ..plain() }, plain(), plain(), |_| {});
    assert_eq!(l.frags[0].x, 72.0);
    assert!(l.lines[0].height < 20.0);
    // A hidden mark doesn't hide it, unless the text is hidden too.
    let hidden = || CharProps { hidden: Some(true), ..plain() };
    assert!(!numbered(plain(), hidden(), plain(), |_| {}).label.unwrap().0.style.hidden);
}

#[test]
fn a_hidden_paragraph_shows_no_number() {
    let mut doc = Document::default();
    let numbering = Arc::make_mut(&mut doc.numbering);
    numbering.abstracts.push(AbstractNum { id: 0, levels: vec![Level::new(0, NumFormat::Decimal, "%1.", 1440, 720)], multi_level_type: None, style_link: None, num_style_link: None, source_xml: None });
    numbering.nums.push(Num { id: 1, abstract_id: 0, overrides: Vec::new() });
    let mut p = Paragraph::new("text", Arc::new(CharProps { hidden: Some(true), ..plain() }));
    p.mark = p.runs[0].props.clone();
    p.props.numbering = Some(Some(NumRef { num_id: 1, level: 0 }));
    doc.body = vec![Block::para(p), Block::para(Paragraph::new("last", Arc::default()))];
    let l = Engine::new().layout(&doc);
    assert!(l.pages[0].items.iter().all(|i| !matches!(i, Item::Para(p) if p.layout.label.as_ref().is_some_and(|(l, _)| !l.style.hidden))));
}

#[test]
fn no_leading_leaves_out_the_fonts_leading() {
    let height = |mode: u8, no_leading: bool| {
        let mut doc = Document::default();
        let s = Arc::make_mut(&mut doc.settings);
        (s.compat_mode, s.no_leading) = (mode, no_leading);
        doc.body = vec![Block::para(Paragraph::new("text", Arc::new(CharProps { fonts: Fonts::all("Arial"), size: Some(72), ..plain() })))];
        let l = Engine::new().layout(&doc);
        let Some(Item::Para(pp)) = l.pages[0].items.iter().find(|i| matches!(i, Item::Para(_))) else { panic!("no text") };
        pp.layout.lines[0].height
    };
    let less = height(14, false) - height(14, true);
    assert!((less - 1.18).abs() < 0.3, "{less}");
    assert_eq!(height(15, false), height(15, true));
}
