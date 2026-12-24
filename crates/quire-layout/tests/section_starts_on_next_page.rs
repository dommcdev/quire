//! A continuous section that goes on low on a page: what doesn't fit in its first column doesn't go in
//! the others beside it but on the next page; and when none of it fits, that page is its first one,
//! with its first-page header and its number. Measured in Word.
use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

fn para(text: &str, line: LineSpacing) -> Paragraph {
    let run = CharProps { fonts: Fonts::all("Arial"), size: Some(24), ..Default::default() };
    let mut p = Paragraph::new(text, Arc::new(run));
    p.props = ParaProps { line: Some(line), space_before: Some(0), space_after: Some(0), ..Default::default() };
    p
}

/// The words of each page with their column, and the pages' numbers. The section starts `room` twips
/// above the first page's bottom.
fn pages(room: i32, columns: u16, mode: u8) -> (Vec<String>, Vec<u32>) {
    let single = LineSpacing::Multiple(1.0);
    let first = Section { start: SectionStart::Continuous, ..Default::default() };
    let height = first.page_h - first.margin_top - first.margin_bottom;
    let mut lead = para("Lead", single);
    lead.section = Some(Arc::new(first.clone()));
    let mut d = Document { body: vec![Block::para(para("", LineSpacing::Exact(height - room - 276))), Block::para(lead)], ..Default::default() };
    d.body.extend((0..5).map(|i| Block::para(para(&format!("W{i}"), single))));
    d.final_section = Arc::new(Section { columns: columns as _, page_num_start: Some(7), ..first });
    let settings = Arc::make_mut(&mut d.settings);
    (settings.compat_mode, settings.no_compat_mode) = (mode, false);
    let l = Engine::new().layout(&d);
    let words = |p: &quire_layout::Page| {
        let w = p.items.iter().filter_map(|i| if let Item::Para(p) = i { Some(p) } else { None }).filter(|p| !p.layout.shaped.text.is_empty());
        w.map(|w| format!("{}{}", w.layout.shaped.text, if w.x > p.w / 2.0 { "b" } else { "a" })).collect::<Vec<_>>().join(" ")
    };
    (l.pages.iter().map(words).collect(), l.pages.iter().map(|p| p.number).collect())
}

#[test]
fn a_section_goes_on_the_next_page_when_nothing_of_it_fits() {
    for mode in [14, 15] {
        let check = |room, columns, first: &str, second: &str, number| {
            assert_eq!(pages(room, columns, mode), (vec![first.to_owned(), second.to_owned()], vec![1, number]), "{room} {columns} {mode}");
        };
        check(200, 2, "Leada", "W0a W1a W2a W3a W4a", 7);
        check(330, 2, "Leada W0a W1b", "W2a W3a W4a", 8);
        check(200, 1, "Leada", "W0a W1a W2a W3a W4a", 7);
        check(330, 1, "Leada W0a", "W1a W2a W3a W4a", 8);
    }
}
