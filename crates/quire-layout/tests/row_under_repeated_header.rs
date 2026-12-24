//! A row that starts a page under its table's repeated headers: up to Word 2010 its text is below
//! their bottom border, from Word 2013 on as far down as after the row before it (measured in Word).
use std::sync::Arc;

use quire_layout::{Engine, Item};
use quire_model::*;

/// How far down the first line is of the first row on each of the first two pages, below the headers.
fn first_lines(compat: u16, head: i32, rows: i32) -> [f32; 2] {
    let border = |size| Some(Border { style: BorderStyle::Single, size, space: 0, color: Color::Auto });
    let mut t = Table::new(40, 1, 6000, Arc::default());
    for (i, row) in t.rows.iter_mut().enumerate() {
        row.props.header = i == 0;
        row.props.cant_split = true;
        row.cells[0].props.borders.bottom = border(if i == 0 { head } else { rows } as _);
        row.cells[0].blocks = vec![Block::para(Paragraph::new("text", Arc::default())); 2];
    }
    let mut doc = Document { body: vec![Block::Table(Arc::new(t))], ..Default::default() };
    Arc::make_mut(&mut doc.settings).compat_mode = compat as _;
    let out = Engine::new().layout(&doc);
    [0, 1].map(|p| {
        let y: Vec<f32> = out.pages[p].items.iter().filter_map(|i| if let Item::Para(p) = i { Some(p.oy) } else { None }).collect();
        y[2] - y[1]
    })
}

#[test]
fn up_to_word_2010_it_is_below_their_border() {
    for (head, rows) in [(48, 4), (4, 48)] {
        let [first, next] = first_lines(14, head, rows);
        assert!((first - next).abs() < 0.05, "{first} {next}");
    }
}

#[test]
fn from_word_2013_on_it_keeps_its_height() {
    let [first, next] = first_lines(15, 48, 4);
    assert!((first - next - 5.5).abs() < 0.05, "{first} {next}");
}
