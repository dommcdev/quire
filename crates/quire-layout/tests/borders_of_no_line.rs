//! A paragraph's borders of `none` keep their space, `nil` ones don't, and each side comes from the style
//! on its own. Measured in Word.
use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

const LINE: Border = Border { style: BorderStyle::Single, size: 8, space: 6, color: Color::Auto };
const ROOM: Border = Border { space: 6, ..Border::NONE };

/// The gaps before the second, third and last of four paragraphs, over those of plain ones; the middle
/// two have these borders.
fn gaps(style: Borders, second: Borders, third: Borders) -> [f32; 3] {
    let tops = |on: bool| {
        let para = |b: Option<Borders>| {
            let mut p = Paragraph::new("x", Default::default());
            p.props = ParaProps { style: b.is_some().then(|| "B".into()), borders: b, ..Default::default() }.into();
            Block::para(p)
        };
        let mut d = Document { body: vec![para(None), para(on.then_some(second)), para(on.then_some(third)), para(None)].into(), ..Default::default() };
        let b = Style { para: ParaProps { borders: Some(style), ..Default::default() }, ..Style::para("B", "B") };
        d.styles = Arc::new(StyleSheet::new(CharProps::default(), ParaProps::default(), vec![b]));
        let l = Engine::new().layout(&d);
        l.pages[0].items.iter().filter_map(|i| if let Item::Para(p) = i { Some(p.oy + p.layout.lines[0].top) } else { None }).collect::<Vec<_>>()
    };
    let (a, b) = (tops(true), tops(false));
    std::array::from_fn(|i| ((a[i + 1] - a[i] - b[i + 1] + b[i]) * 10.0).round() / 10.0)
}

#[test]
fn borders_of_none_keep_their_space() {
    let no = Borders::default();
    let ends = |b: Border| Borders { top: Some(b), bottom: Some(b), ..no };
    assert_eq!(gaps(no, ends(ROOM), ends(ROOM)), [6.0, 0.0, 6.0]);
    assert_eq!(gaps(no, ends(Border::NIL), ends(Border::NIL)), [0.0; 3]);
    let between = Borders { between: Some(ROOM), ..no };
    assert_eq!(gaps(no, between, between), [0.0, 12.0, 0.0]);
}

#[test]
fn sides_come_from_the_style_one_by_one() {
    let no = Borders::default();
    let style = Borders { top: Some(LINE), bottom: Some(LINE), ..no };
    let own = Borders { bottom: Some(ROOM), ..no };
    assert_eq!(gaps(style, own, own), [7.0, 0.0, 6.0]);
}

#[test]
fn a_side_not_given_joins_one_of_none_but_not_nil() {
    let no = Borders::default();
    let bottom = Borders { bottom: Some(LINE), ..no };
    assert_eq!(gaps(no, bottom, Borders { top: Some(Border::NONE), ..bottom })[1], 0.0);
    assert_eq!(gaps(no, bottom, Borders { top: Some(Border::NIL), ..bottom })[1], 7.0);
}
