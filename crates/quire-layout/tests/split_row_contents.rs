//! What goes on each page of a table row that a page break parts: its text aligned in the first
//! part, footnotes with the lines they're for and the space after paragraphs. Measured in Word.
use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

fn line(text: &str, height: i32) -> Paragraph {
    let mut p = Paragraph::new(text, Arc::default());
    p.props.line = Some(LineSpacing::Exact(height));
    p.props.widow_control = Some(false);
    p
}

/// A row of `cells` with `room` points of the page left for it.
fn doc(room: i32, cells: Vec<(VAlign, Vec<Paragraph>)>) -> Document {
    let mut d = Document::default();
    Arc::make_mut(&mut d.settings).compat_mode = 15;
    let s = &d.final_section;
    let mut t = Table::new(1, cells.len(), 6000, Arc::default());
    t.props.borders = None;
    for (c, (align, paras)) in t.rows[0].cells.iter_mut().zip(cells) {
        c.props.v_align = align;
        c.props.margins = Margins { top: Some(0), bottom: Some(0), ..Default::default() };
        c.blocks = paras.into_iter().map(Block::para).collect();
    }
    let filler = line("filler", s.page_h - s.margin_top - s.margin_bottom - room * 20);
    d.body = vec![Block::para(filler), Block::Table(Arc::new(t)), Block::para(line("end", 240))];
    d
}

/// The texts on each page and how far down the page's body they are.
fn pages(d: &Document) -> Vec<Vec<(String, f32)>> {
    let top = d.final_section.margin_top as f32 / 20.0;
    let text = |i: &Item| match i {
        Item::Para(p) if &*p.layout.shaped.text != "filler" => Some((p.layout.shaped.text.to_string(), p.oy - top)),
        _ => None,
    };
    Engine::new().layout(d).pages.iter().map(|p| p.items.iter().filter_map(text).collect()).collect()
}

fn lines(name: &str, n: usize) -> Vec<Paragraph> {
    (1..=n).map(|i| line(&format!("{name}{i}"), 240)).collect()
}

fn has(page: &[(String, f32)], text: &str) -> bool {
    page.iter().any(|t| t.0 == text)
}

#[test]
fn text_is_aligned_in_the_first_part_of_its_row() {
    let d = doc(108, vec![(VAlign::Center, lines("c", 1)), (VAlign::Bottom, lines("b", 1)), (VAlign::Center, lines("d", 12)), (VAlign::Top, lines("t", 20))]);
    let p = pages(&d);
    assert_eq!(p.len(), 2, "{p:?}");
    let start = p[0].iter().find(|t| t.0 == "t1").unwrap().1;
    let at = |page: usize, text: &str| p[page].iter().find(|t| t.0 == text).unwrap_or_else(|| panic!("{text} {p:?}")).1;
    assert!(has(&p[0], "t9") && has(&p[1], "t10"));
    // Centered and lowered in the nine lines there.
    assert!((at(0, "c1") - start - 48.0).abs() < 0.1, "{p:?}");
    assert!((at(0, "b1") - start - 96.0).abs() < 0.1, "{p:?}");
    // What goes on is at the top of both parts.
    assert!((at(0, "d1") - start).abs() < 0.1 && (at(1, "d10") - at(1, "t10")).abs() < 0.1, "{p:?}");
}

/// A row of twenty lines with a note of three to line `at`.
fn noted(at: usize) -> Vec<Vec<(String, f32)>> {
    let mut t = lines("t", 20);
    let len = t[at - 1].text.len();
    t[at - 1].insert_object(len, Inline::FootnoteRef(1), &Arc::default());
    let mut d = doc(108, vec![(VAlign::Top, t)]);
    d.footnotes = Arc::new(vec![Note { id: 1, mark: None, blocks: lines("n", 3).into_iter().map(Block::para).collect() }]);
    pages(&d)
}

#[test]
fn notes_are_on_the_page_of_their_line() {
    // One further down takes no room from the part before.
    let p = noted(15);
    assert!(has(&p[0], "t9") && !has(&p[0], "n1"), "{p:?}");
    assert!(has(&p[1], "t10") && has(&p[1], "n1") && has(&p[1], "n3"), "{p:?}");
    // One that doesn't fit with its line takes that along.
    let p = noted(9);
    assert!(has(&p[0], "t8") && !has(&p[0], "n1"), "{p:?}");
    assert!(p[1].iter().any(|t| t.0.starts_with("t9")) && has(&p[1], "n3"), "{p:?}");
    // The lines after one that fits make room for it.
    let p = noted(3);
    assert!(has(&p[0], "n3") && has(&p[0], "t4") && !has(&p[0], "t7"), "{p:?}");
}

#[test]
fn a_last_line_needs_the_room_for_the_space_after_it() {
    let fits = |room: i32| {
        let mut t = lines("t", 4);
        t[1].props.space_after = Some(400);
        has(&pages(&doc(room, vec![(VAlign::Top, t)]))[0], "t2")
    };
    assert!(!fits(43) && fits(45));
}
