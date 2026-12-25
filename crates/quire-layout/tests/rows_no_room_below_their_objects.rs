//! Before Word 2013, rows that have no room on the page below the objects of their own cells, and
//! the cell margin that lets such objects push their row at all. Measured in Word.
use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

const RECT: [(i32, i32); 5] = [(0, 0), (0, 21600), (21600, 21600), (21600, 0), (0, 0)];

fn para(text: &str) -> Paragraph {
    let mut p = Paragraph::new(text, Arc::default());
    p.props.line = Some(LineSpacing::Exact(240));
    (p.props.space_before, p.props.space_after) = (Some(0), Some(0));
    p
}

/// Page and distance from the top of the page's text of each paragraph with an `r`: three rows
/// of 20pt on a page with 200pt for text, and a paragraph. The second row has an object `height`
/// high, 3pt down, in cell `cell`; its last cell's right margin is `margin`.
fn places(wrap: Wrap, cell: usize, height: i64, margin: i32) -> Vec<(usize, f32)> {
    let mut t = Table::new(3, 2, 9550, Arc::default());
    t.props.fixed_layout = true;
    t.props.width = TblWidth { w: 9550, kind: WidthType::Dxa };
    for (i, row) in t.rows.iter_mut().enumerate() {
        row.props.height = Some((400, HeightRule::Exact));
        for c in 0..2 {
            let mut p = para(&if c == 0 { format!("r{i}") } else { String::new() });
            if (i, c) == (1, cell) {
                let anchor = Anchor { wrap, y: 3 * 12_700, dist: [0; 4], layout_in_cell: false, wrap_polygon: (wrap == Wrap::Tight).then(|| RECT.to_vec()), ..Default::default() };
                let image = Image { media: "x.png".into(), cx: 90 * 12_700, cy: height * 12_700, alt: None, crop: [0.0; 4], adjust: Default::default(), anchor: Some(anchor), source_xml: None };
                p.insert_object(0, Inline::Image(image), &Arc::default());
            }
            row.cells[c].blocks = vec![Block::para(p)];
        }
        row.cells[1].props.margins.right = Some(if i == 1 { margin } else { 108 });
    }
    let mut d = Document { body: vec![Block::Table(Arc::new(t)), Block::para(para("r3"))], ..Default::default() };
    Arc::make_mut(&mut d.settings).compat_mode = 11;
    let s = Arc::make_mut(&mut d.final_section);
    s.page_h = s.margin_top + s.margin_bottom + 4000;
    let l = Engine::new().layout(&d);
    let mut at = Vec::new();
    for (n, page) in l.pages.iter().enumerate() {
        for it in &page.items {
            if let Item::Para(p) = it && p.layout.shaped.text.contains('r') {
                at.push((n, (p.oy + p.layout.lines[0].top).round()));
            }
        }
    }
    let first: f32 = at[0].1;
    at.into_iter().map(|(n, y)| (n, y - first)).collect()
}

#[test]
fn a_row_with_room_below_its_object_goes_there() {
    for (wrap, cell) in [(Wrap::Tight, 0), (Wrap::Tight, 1), (Wrap::Square, 0), (Wrap::Square, 1)] {
        assert_eq!(places(wrap, cell, 100, 0), [(0, 0.0), (0, 123.0), (0, 143.0), (0, 163.0)], "{wrap:?} {cell}");
    }
}

#[test]
fn a_row_without_room_goes_on_with_an_object_it_opens_with() {
    for wrap in [Wrap::Tight, Wrap::Square] {
        assert_eq!(places(wrap, 0, 165, 0), [(0, 0.0), (1, 168.0), (2, 0.0), (2, 20.0)], "{wrap:?}");
    }
}

#[test]
fn a_row_without_room_stays_beside_an_object_of_a_later_cell() {
    for wrap in [Wrap::Tight, Wrap::Square] {
        assert_eq!(places(wrap, 1, 165, 0), [(0, 0.0), (0, 20.0), (1, 0.0), (1, 20.0)], "{wrap:?}");
    }
}

#[test]
fn the_text_area_of_the_last_cell_decides_if_a_row_sticks_out() {
    // The table ends 82 twips right of the column, but the cell's text doesn't.
    assert_eq!(places(Wrap::Tight, 0, 100, 108)[1], (0, 20.0));
    assert_eq!(places(Wrap::Tight, 0, 100, 0)[1], (0, 123.0));
}
