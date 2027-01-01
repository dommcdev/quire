use std::sync::Arc;

use quire_layout::{Engine, Item};
use quire_model::*;

#[test]
fn column_separator_edges_round_by_themselves() {
    // Word's `column-rule` prints (modes 11 and 15): the line between
    // columns is 0.75 pt wide centred in the gap, each edge rounded to a
    // 600 dpi dot by itself. Left margin 1008, right 1121, gap 721 twips
    // puts the centre at 6063.5 twips, so the edges are dots 2523 and 2530.
    let mut doc = Document::default();
    let sect = Arc::make_mut(&mut doc.final_section);
    sect.margin_left = 1008;
    sect.margin_right = 1121;
    sect.margin_top = 1417;
    sect.margin_bottom = sect.page_h - sect.margin_top - 2400;
    sect.columns = 2;
    sect.column_space = 721;
    sect.column_sep = true;
    doc.body = (0..13)
        .map(|i| {
            let mut p = Paragraph::new(&format!("Line {i}"), Arc::default());
            p.props.line = Some(LineSpacing::Exact(240));
            p.props.space_after = Some(0);
            Block::para(p)
        })
        .collect();
    let layout = Engine::new().layout(&doc);
    let lines: Vec<[i32; 4]> = layout.pages[0]
        .items
        .iter()
        .filter_map(|it| match it {
            Item::Line { x, y, w, h, grid: true, .. } => {
                let dot = |pt: f32| (f64::from(pt) / 0.12).round() as i32;
                Some([dot(*x), dot(x + w), dot(*y), dot(y + h)])
            }
            _ => None,
        })
        .collect();
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert_eq!([lines[0][0], lines[0][1]], [2523, 2530]);
    // Top margin 1417 twips snaps to dot 590; ten exact 240-twip lines
    // fill the first column, ending 1000 dots lower.
    assert_eq!([lines[0][2], lines[0][3]], [590, 1590]);
}
