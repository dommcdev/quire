//! Borders above and below a row's text share the room of its cells' margins: text starts below
//! the cells' own top borders with their margins, and below the row above's borders; cells without
//! a bottom border have that of the others in their margin (measured in Word, in points).
use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

/// Top and bottom border in eighths of a point, top and bottom margin in twips.
type Edges = (u16, u16, i32, i32);

/// The distance between the lines of two rows like this, less the line's height.
fn room(a: Edges, b: Edges) -> f32 {
    let line = |w: u16| Some(Border { style: if w > 0 { BorderStyle::Single } else { BorderStyle::None }, ..Border::single(w, Rgb(0)) });
    let cell = |(top, bottom, mt, mb): Edges| {
        let mut p = Paragraph::new("x", Arc::new(CharProps { size: Some(20), ..Default::default() }));
        p.props.line = Some(LineSpacing::Exact(230));
        let mut c = Cell { blocks: vec![Block::para(p)], ..Cell::empty(2000, Arc::default()) };
        (c.props.borders.top, c.props.borders.bottom) = (line(top), line(bottom));
        (c.props.margins.top, c.props.margins.bottom) = (Some(mt), Some(mb));
        c
    };
    let mut t = Table::new(4, 2, 4000, Arc::default());
    t.rows.iter_mut().for_each(|r| r.cells = vec![cell(a), cell(b)]);
    let d = Document { body: vec![Block::Table(Arc::new(t)), Block::para(Paragraph::default())], ..Default::default() };
    let l = Engine::new().layout(&d);
    let ys: Vec<f32> = l.pages[0].items.iter().filter_map(|i| if let Item::Para(p) = i { Some(p.oy) } else { None }).collect();
    ys[4] - ys[2] - 11.5
}

#[test]
fn borders_and_margins_of_rows() {
    let near = |a, b, expected: f32| {
        let is = room(a, b);
        assert!((is - expected).abs() < 0.06, "{a:?} {b:?}: {is} instead of {expected}");
    };
    let none = (0, 0, 48, 48);
    near((6, 6, 48, 48), none, 5.55);
    near((6, 6, 15, 15), none, 4.05);
    near((24, 24, 15, 15), none, 4.5);
    near((6, 6, 15, 15), (0, 0, 100, 48), 6.65);
    // Only the row's own bottom borders are in the margin, not the top ones below it.
    near((6, 0, 15, 15), (0, 0, 100, 48), 7.4);
    // Those of the row above are above the text, but not above its margin too.
    near((0, 24, 15, 15), (0, 24, 15, 15), 3.75);
    near((0, 24, 48, 100), (0, 24, 48, 100), 8.0);
}
