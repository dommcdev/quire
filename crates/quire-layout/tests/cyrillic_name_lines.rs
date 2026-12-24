//! Lines in Times New Roman CYR and the like, which Word breaks as if their Cyrillic letters were
//! Calibri's, with room for it below what a page has of a paragraph. Measured in Word.
use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

fn para(text: &str, font: &str, width: f32) -> Paragraph {
    let props = CharProps { fonts: Fonts::all(font), size: Some(24), ..Default::default() };
    let mut p = Paragraph::new(text, Arc::new(props));
    p.props = ParaProps { line: Some(LineSpacing::Multiple(1.0)), space_before: Some(0), space_after: Some(0), indent_right: Some(((468.0 - width) * 20.0).round() as i32), widow_control: Some(false), ..Default::default() };
    p
}

/// How many words are on the first line of `text` in a column `width` wide.
fn words(text: &str, font: &str, width: f32) -> usize {
    let l = Engine::new().layout(&Document { body: vec![Block::para(para(text, font, width))], ..Default::default() });
    let Item::Para(p) = &l.pages[0].items[0] else { panic!() };
    text[p.layout.lines[0].bytes.start as usize..p.layout.lines[0].bytes.end as usize].split_whitespace().count()
}

#[test]
fn lines_break_as_if_in_calibri() {
    // The text, how many of its words, how wide they are, and how much wider the column has to be.
    for (text, n, width, more) in [
        ("категориям потребителей Тверской области конец", 4, 225.3, 2.6),
        ("категориям категориям категориям категориям категориям области конец", 6, 346.3, 4.6),
        ("либо иные специализированные потребительские кооперативы конец", 5, 323.5, 7.0),
        ("01.01.2017 01.01.2017 31.12.2017 31.12.2017 05.06.2018 конец", 5, 282.0, 0.0),
    ] {
        assert_eq!(words(text, "Times New Roman", width + 0.4), n, "{text}");
        assert_eq!(words(text, "Times New Roman CYR", width + more + 0.4), n, "{text}");
        assert_eq!(words(text, "Times New Roman CYR", width + more - 0.6), n - 1, "{text}");
    }
    // Narrower letters fit where they reach past the edge.
    assert_eq!(words("с к и с к и с к и с к и с к и с к и с к и области конец", "Times New Roman CYR", 224.3), 22);
}

/// How many lines of a cell's paragraph, one letter each, each page has.
fn lines(font: &str) -> Vec<usize> {
    let mut t = Table::new(1, 1, 9360, Arc::default());
    t.rows[0].cells[0].blocks = vec![Block::para(para(&["н"; 100].join(&LINE_BREAK.to_string()), font, 400.0))];
    let l = Engine::new().layout(&Document { body: vec![Block::Table(t.into())], ..Default::default() });
    l.pages.iter().map(|p| p.items.iter().map(|i| if let Item::Para(p) = i { p.lines.len() } else { 0 }).max().unwrap_or(0)).collect()
}

#[test]
fn a_part_of_a_cell_has_the_room_below_it() {
    // Lines of 13.8pt, and 14.65pt with the room.
    assert_eq!(lines("Times New Roman"), [46, 46, 8]);
    assert_eq!(lines("Times New Roman CYR"), [44, 44, 12]);
}
