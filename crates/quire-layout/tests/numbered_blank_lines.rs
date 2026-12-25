//! A numbered paragraph with only tabs and spaces has the height of an empty one: its mark's, however
//! large they are. Measured in Word.
use quire_layout::{Engine, Item};
use quire_model::numbering::{Level, NumFormat};
use quire_model::*;
use std::sync::Arc;

/// The height of a numbered paragraph's line, in points: 1.5 lines of Arial.
fn height(text: &str, size: u16, mark: u16, label: u16) -> f32 {
    let arial = |size| CharProps { fonts: Fonts { ascii: Some(FontRef::Name("Arial".into())), h_ansi: Some(FontRef::Name("Arial".into())), ..Default::default() }, size: Some(size), ..Default::default() };
    let mut d = Document::default();
    let level = Level { chars: arial(label), ..Level::new(0, NumFormat::Decimal, "%1.", 720, 720) };
    let num_id = Arc::make_mut(&mut d.numbering).add_levels(vec![level]);
    let mut p = Paragraph::new(text, Arc::new(arial(size)));
    p.mark = Arc::new(arial(mark));
    p.props = ParaProps { numbering: Some(Some(NumRef { num_id, level: 0 })), line: Some(LineSpacing::Multiple(1.5)), ..Default::default() };
    d.body = vec![Block::para(p)];
    let l = Engine::new().layout(&d);
    let Item::Para(p) = &l.pages[0].items[0] else { panic!() };
    p.layout.lines[0].height
}

#[test]
fn the_mark_sizes_a_numbered_line_of_blanks() {
    for (mark, label) in [(22, 22), (40, 22), (22, 60)] {
        let empty = height("", mark, mark, label);
        for text in ["\t", " ", "\t \t"] {
            for size in [22, 40] {
                let h = height(text, size, mark, label);
                assert!((h - empty).abs() < 0.05, "{text:?} of {size}, mark {mark}, label {label}: {h} for {empty}");
            }
        }
    }
    // 11pt: 12.65 by 1.5.
    let h = height("\t", 22, 22, 22);
    assert!((h - 18.97).abs() < 0.1, "{h}");
}
