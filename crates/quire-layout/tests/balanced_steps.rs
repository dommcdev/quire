//! Before Word 2013, columns whose text doesn't fit when divided evenly grow by the average height of the
//! lines that did until it does. Measured in Word.
use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

/// How many lines each column has, for lines of these heights.
fn lines(columns: u16, heights: &[i32]) -> Vec<usize> {
    let section = |columns, start| Section { page_w: 12240, page_h: 15840, margin_left: 1440, margin_right: 1440, margin_top: 1440, margin_bottom: 1440, columns, column_space: 720, start, ..Default::default() };
    let para = |height: i32| {
        let mut p = Paragraph::new("x", Arc::default());
        p.props = ParaProps { line: Some(LineSpacing::Exact(height * 20)), ..Default::default() };
        p
    };
    let mut paras: Vec<Paragraph> = heights.iter().map(|&h| para(h)).collect();
    paras.last_mut().unwrap().section = Some(Arc::new(section(columns, SectionStart::NextPage)));
    paras.push(para(20));
    let mut d = Document { body: paras.into_iter().map(Block::para).collect(), ..Default::default() };
    d.final_section = Arc::new(section(1, SectionStart::Continuous));
    Arc::make_mut(&mut d.settings).compat_mode = 14;
    let l = Engine::new().layout(&d);
    let mut out: Vec<(f32, usize)> = Vec::new();
    for i in &l.pages[0].items {
        let Item::Para(p) = i else { continue };
        if p.path[0] as usize == heights.len() {
            continue;
        }
        match out.last_mut() {
            Some((x, n)) if *x == p.x => *n += 1,
            _ => out.push((p.x, 1)),
        }
    }
    out.into_iter().map(|c| c.1).collect()
}

#[test]
fn balanced_columns_grow_by_the_average_line() {
    let of = |a: (usize, i32), b: (usize, i32)| [vec![a.1; a.0], vec![b.1; b.0]].concat();
    for (columns, heights, word) in [
        (2, of((10, 12), (3, 30)), vec![10, 3]),
        (2, of((12, 12), (3, 30)), vec![10, 5]),
        (2, of((3, 30), (7, 12)), vec![4, 6]),
        (2, of((3, 30), (12, 12)), vec![6, 9]),
        (2, vec![30, 30, 16, 10, 16, 30, 30], vec![5, 2]),
        (3, vec![30, 10, 45, 20, 45, 10, 16], vec![2, 2, 3]),
        (3, vec![12, 20, 10, 20, 30, 30, 16], vec![4, 2, 1]),
    ] {
        assert_eq!(lines(columns, &heights), word, "{columns} {heights:?}");
    }
}
