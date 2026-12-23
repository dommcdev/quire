//! Paragraphs in a row with the same borders, or shaded ones without any, share a box if its sides
//! are the same: the upper one's shading covers its space after, also at the end of a page, and the
//! lower one's what's left of its space before. Measured in Word.
use quire_layout::*;
use quire_model::*;
use std::sync::Arc;

const UP: Rgb = Rgb(0xFFFF00);
const LOW: Rgb = Rgb(0x00FF00);

/// A line of 24pt.
fn para(shading: Option<Rgb>, before: i32, after: i32, borders: Option<Borders>) -> Paragraph {
    let mut p = Paragraph::new("x", Arc::new(CharProps { fonts: Fonts::all("Calibri"), size: Some(20), ..Default::default() }));
    p.props.space_before = Some(before);
    p.props.space_after = Some(after);
    p.props.line = Some(LineSpacing::Exact(480));
    p.props.shading = shading.map(Some);
    p.props.borders = borders;
    p
}

fn layout(paras: Vec<Paragraph>) -> DocLayout {
    let mut d = Document { body: paras.into_iter().map(Block::para).collect(), ..Default::default() };
    Arc::make_mut(&mut d.settings).compat_mode = 15;
    Engine::new().layout(&d)
}

/// The top and bottom of what's filled with `color`, from the page's top margin.
fn fill(p: &Page, color: Rgb) -> [i32; 2] {
    let mut all = p.items.iter().filter_map(|i| match i {
        Item::Rect { y, h, color: c, .. } if *c == color => Some([y - 72.0, y + h - 72.0].map(|v| v.round() as i32)),
        _ => None,
    });
    let one = all.next().expect("shading");
    assert!(all.next().is_none());
    one
}

fn boxed(between: bool) -> Option<Borders> {
    let b = Some(Border { style: BorderStyle::Single, size: 8, space: 4, color: Color::Auto });
    Some(Borders { top: b, bottom: b, left: b, right: b, between: b.filter(|_| between), ..Default::default() })
}

#[test]
fn shading_covers_the_space_between() {
    let l = layout(vec![para(Some(UP), 0, 200, None), para(Some(LOW), 600, 200, None), para(None, 0, 0, None)]);
    assert_eq!((fill(&l.pages[0], UP), fill(&l.pages[0], LOW)), ([0, 34], [34, 78]));
}

#[test]
fn not_between_other_sides() {
    let mut low = para(Some(LOW), 600, 200, None);
    low.props.indent_left = Some(20);
    let l = layout(vec![para(Some(UP), 0, 200, None), low.clone()]);
    assert_eq!((fill(&l.pages[0], UP), fill(&l.pages[0], LOW)), ([0, 24], [54, 78]));
    // A hanging first line makes up for the indent.
    low.props.indent_first = Some(-20);
    let l = layout(vec![para(Some(UP), 0, 200, None), low]);
    assert_eq!((fill(&l.pages[0], UP), fill(&l.pages[0], LOW)), ([0, 34], [34, 78]));
}

#[test]
fn a_line_between_is_below_the_upper_ones_space() {
    let l = layout(vec![para(Some(UP), 0, 200, boxed(true)), para(Some(LOW), 600, 0, boxed(true))]);
    // The top line, its room, the text, its space after and the room above the line.
    let room = l.pages[0].items.iter().filter_map(|i| if let Item::Rect { y, h, color: UP, .. } = i { Some((y + h - 72.0).round() as i32) } else { None }).max();
    assert_eq!(room, Some(5 + 24 + 10 + 4));
    assert_eq!(fill(&l.pages[0], LOW)[0], 44);
}

#[test]
fn a_box_goes_on_on_the_next_page() {
    for borders in [None, boxed(false)] {
        let pad = if borders.is_some() { 5 } else { 0 };
        let l = layout(vec![para(None, 0, 11000, None), para(Some(UP), 0, 100, borders), para(Some(LOW), 600, 0, borders)]);
        assert_eq!(l.pages.len(), 2);
        assert_eq!(fill(&l.pages[0], UP)[1], 574 + pad + 24 + 5);
        // Up into the margin.
        assert_eq!(fill(&l.pages[1], LOW)[0], -25);
    }
    let mut low = para(Some(LOW), 0, 0, None);
    low.props.page_break_before = Some(true);
    assert_eq!(fill(&layout(vec![para(Some(UP), 0, 100, None), low]).pages[0], UP), [0, 24]);
}

#[test]
fn stripes_are_a_pattern_while_the_shading_is_theirs() {
    let pattern = ShadePattern { dots: 0xFFFF_FFFF_0000_0000, fore: LOW, back: UP, mean: Rgb(0x80FF00) };
    let mut p = para(Some(pattern.mean), 0, 0, None);
    p.props.shade_pattern = Some(pattern);
    let has = |p: &Paragraph| layout(vec![p.clone()]).pages[0].items.iter().any(|i| matches!(i, Item::Pattern { .. }));
    assert!(has(&p));
    p.props.shading = Some(Some(UP));
    assert!(!has(&p));
}
