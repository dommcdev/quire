//! The edge two cells share shows the stronger of their borders (measured in Word): any over
//! `nil`, solid over dashed over dotted, then the wider, then the darker. A cell's own
//! `w:insideH`/`w:insideV` do nothing. Horizontal lines hang from the row's edge and vertical
//! ones are centred on the column's.

use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

const RED: Rgb = Rgb(0xFF0000);
const BLUE: Rgb = Rgb(0x0000FF);

fn styled(style: BorderStyle, size: u16, color: Rgb) -> Option<Border> {
    Some(Border { style, ..Border::single(size, color) })
}

fn single(size: u16, color: Rgb) -> Option<Border> {
    styled(BorderStyle::Single, size, color)
}

fn nil() -> Option<Border> {
    styled(BorderStyle::None, 0, Rgb::BLACK)
}

/// The lines of a 2 × 2 table with these borders of its own and changes to its cells: x, y, width,
/// height from the table's corner (each once), and colour.
fn lines(table: Borders, change: impl Fn(&mut Table)) -> Vec<([f32; 4], Rgb)> {
    let mut t = Table::new(2, 2, 4000, Arc::default());
    t.props.borders = Some(table);
    t.props.fixed_layout = true;
    for row in &mut t.rows {
        row.props.height = Some((400, HeightRule::Exact));
    }
    change(&mut t);
    let mut d = Document::default();
    d.body = vec![Block::Table(Arc::new(t)), Block::para(Paragraph::new("", Arc::default()))];
    let l = Engine::new().layout(&d);
    let mut out = Vec::new();
    for i in &l.pages[0].items {
        if let Item::Line { x, y, w, h, color, .. } = i {
            let line = ([x - 72.0, y - 72.0, *w, *h], *color);
            if !out.contains(&line) {
                out.push(line);
            }
        }
    }
    out
}

/// The colours and sizes of the lines on the edge between the two cells of the first column, and
/// of the first row.
fn shared(table: Borders, change: impl Fn(&mut Table)) -> [Vec<(f32, Rgb)>; 2] {
    let all = lines(table, change);
    let down = all.iter().filter(|(r, _)| r[2] > r[3] && r[0] < 50.0 && (r[1] - 20.0).abs() < 4.0).map(|(r, c)| (r[3], *c)).collect();
    let across = all.iter().filter(|(r, _)| r[3] > r[2] && r[1] < 10.0 && (r[0] + r[2] / 2.0 - 100.0).abs() < 0.1).map(|(r, c)| (r[2], *c)).collect();
    [down, across]
}

#[test]
fn the_stronger_border_shows() {
    let none = Borders::default();
    let inside = Borders { between: single(24, RED), inside_v: single(24, RED), ..none };
    let cell = |t: &mut Table, r: usize, c: usize, b: Borders| t.rows[r].cells[c].props.borders = b;
    // A cell's own inside borders: neither lines nor gaps.
    assert_eq!(shared(none, |t| cell(t, 1, 0, inside)), [vec![], vec![]]);
    let red = vec![(3.0, RED)];
    assert_eq!(shared(inside, |t| cell(t, 1, 0, Borders { between: nil(), inside_v: nil(), ..none })), [red.clone(), red.clone()]);
    // `nil` on one side leaves the line; on both it goes.
    assert_eq!(shared(inside, |t| cell(t, 0, 0, Borders { bottom: nil(), right: nil(), ..none })), [red.clone(), red.clone()]);
    let both = shared(inside, |t| {
        cell(t, 0, 0, Borders { bottom: nil(), right: nil(), ..none });
        cell(t, 1, 0, Borders { top: nil(), ..none });
        cell(t, 0, 1, Borders { left: nil(), ..none });
    });
    assert_eq!(both, [vec![], vec![]]);
    // Two borders, whichever cell has which.
    for (win, lose) in [
        (single(24, BLUE), single(8, RED)),
        (single(8, BLUE), styled(BorderStyle::Dashed, 24, RED)),
        (styled(BorderStyle::Dashed, 8, BLUE), styled(BorderStyle::Dotted, 8, RED)),
        (single(8, RED), single(8, BLUE)),
    ] {
        let b = win.unwrap();
        let Color::Rgb(color) = b.color else { unreachable!() };
        for (first, second) in [(win, lose), (lose, win)] {
            let got = shared(none, |t| {
                cell(t, 0, 0, Borders { bottom: first, right: first, ..none });
                cell(t, 1, 0, Borders { top: second, ..none });
                cell(t, 0, 1, Borders { left: second, ..none });
            });
            assert_eq!(got, [vec![(b.width_pt(), color)], vec![(b.width_pt(), color)]], "{win:?} over {lose:?}");
        }
    }
}

#[test]
fn horizontal_lines_hang_from_the_row_edge() {
    let b = single(24, RED);
    let all = lines(Borders { top: b, bottom: b, between: b, ..Default::default() }, |_| {});
    let mut ys: Vec<f32> = all.iter().map(|(r, _)| r[1]).collect();
    ys.sort_by(f32::total_cmp);
    ys.dedup();
    // (An exact last row makes room for the bottom line below it.)
    assert!(ys.iter().zip([0.0, 20.0, 40.0]).all(|(a, b)| (a - b).abs() < 0.1) && ys.len() == 3, "{ys:?}");
}
