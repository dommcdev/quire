//! Where a table's borders are and how far its text keeps from them.
use std::sync::Arc;

use quire_layout::{Engine, Item};
use quire_model::*;

/// Cell text keeps at least half the borders' width from the cell's edges, however small the
/// margins. A thicker right border of the cell before narrows the text but doesn't move it
/// (measured in Word).
#[test]
fn cell_text_keeps_half_the_borders_from_the_edges() {
    let line = |size| Some(Border { style: BorderStyle::Single, size, space: 0, color: Color::Auto });
    // Where the left- and right-aligned texts of a row's cells start and end.
    let sides = |margin: i32, size: u16, thick_right: bool| {
        let mut d = Document::default();
        let mut t = Table::new(2, 3, 4320, Arc::default());
        t.props.cell_margins = Margins { left: Some(margin), right: Some(margin), ..Default::default() };
        t.props.borders = Some(Borders { left: line(size), right: line(size), inside_v: line(size), ..Default::default() });
        for (row, align) in t.rows.iter_mut().zip([Align::Left, Align::Right]) {
            for c in &mut row.cells {
                c.props.width = TblWidth { w: 1440, kind: WidthType::Dxa };
                let mut p = Paragraph::new("Cell", Arc::default());
                p.props.align = Some(align);
                c.blocks = vec![Block::para(p)];
            }
            if thick_right {
                row.cells[1].props.borders.right = line(48);
            }
        }
        d.body = vec![Block::Table(Arc::new(t))];
        let l = Engine::new().layout(&d);
        let edge = l.tables[0].edges[0];
        let paras: Vec<_> = l.pages[0].items.iter().filter_map(|i| if let Item::Para(pp) = i { Some((pp.x - edge, pp.layout.clone())) } else { None }).collect();
        let starts: Vec<f32> = paras[..3].iter().map(|(x, p)| x + p.lines[0].left).collect();
        let shift: Vec<f32> = paras[3..].iter().map(|(x, p)| x + p.lines[0].left).collect();
        (starts, shift)
    };
    let near = |a: &[f32], b: [f32; 3]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 0.06);
    let (l0, r0) = sides(0, 0, false);
    assert!(near(&l0, [0.0, 72.0, 144.0]), "{l0:?}");
    let moved = |r: &[f32]| -> Vec<f32> { r.iter().zip(&r0).map(|(a, b)| b - a).collect() };
    for (margin, size, pad) in [(0, 48, 3.0), (20, 48, 3.0), (108, 48, 5.4), (0, 4, 0.25)] {
        let (l, r) = sides(margin, size, false);
        assert!(near(&l, [pad, 72.0 + pad, 144.0 + pad]), "{margin} {size}: {l:?}");
        assert!(near(&moved(&r), [pad; 3]), "{margin} {size}: {:?}", moved(&r));
    }
    let (l, r) = sides(0, 4, true);
    assert!(near(&l, [0.25, 72.25, 144.25]), "{l:?}");
    assert!(near(&moved(&r), [0.25, 3.0, 3.0]), "{:?}", moved(&r));
}

/// A row's outer cells have the table's side borders wherever the row starts and ends, and the
/// line between two rows runs along the cells of both (measured in Word).
#[test]
fn short_rows_are_closed_by_the_tables_borders() {
    let line = |color| Some(Border { style: BorderStyle::Single, size: 8, space: 0, color: Color::Rgb(Rgb(color)) });
    let mut d = Document::default();
    let mut t = Table::new(2, 2, 2880, Arc::default());
    t.grid = vec![1440; 4];
    t.props.borders = Some(Borders { top: line(1), left: line(2), bottom: line(3), right: line(4), between: line(5), inside_v: line(6), ..Default::default() });
    for c in t.rows.iter_mut().flat_map(|r| &mut r.cells) {
        c.props.width = TblWidth { w: 1440, kind: WidthType::Dxa };
    }
    t.rows[0].props.grid_before = 2;
    t.rows[1].props.grid_after = 2;
    d.body = vec![Block::Table(Arc::new(t))];
    let l = Engine::new().layout(&d);
    let x0 = l.tables[0].edges[0];
    // Where the lines of a colour are: from and to for level ones, the middle of upright ones.
    let at = |c: u32| {
        let mut out: Vec<(i32, i32)> = l.pages[0]
            .items
            .iter()
            .filter_map(|i| match i {
                Item::Line { x, w, h, color, .. } if color.0 == c => Some(if w > h { ((x - x0).round() as i32, (x + w - x0).round() as i32) } else { ((x + w / 2.0 - x0).round() as i32, 0) }),
                _ => None,
            })
            .collect();
        out.sort();
        out
    };
    let ends = |c: u32| (at(c).iter().map(|l| l.0).min().unwrap(), at(c).iter().map(|l| l.1).max().unwrap());
    assert_eq!((at(2), at(4), at(6)), (vec![(0, 0), (144, 0)], vec![(144, 0), (288, 0)], vec![(72, 0), (216, 0)]));
    let near = |(a, b): (i32, i32), (c, d): (i32, i32)| (a - c).abs() < 2 && (b - d).abs() < 2;
    assert!(near(ends(1), (144, 288)) && near(ends(5), (0, 288)) && near(ends(3), (0, 144)), "{:?} {:?} {:?}", at(1), at(5), at(3));
}
