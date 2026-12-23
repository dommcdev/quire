//! Paragraph and page borders of two strokes are a box inside another; dotted and dashed lines are
//! solid at the corners (measured in Word).

use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

fn side(style: BorderStyle, size: u16) -> Option<Border> {
    Some(Border { style, size, space: 4, color: Color::Auto })
}

fn layout(style: BorderStyle, size: u16, page: bool) -> DocLayout {
    let s = side(style, size);
    let borders = Borders { top: s, bottom: s, left: s, right: s, between: s, ..Default::default() };
    let mut doc = Document::default();
    let mut props = ParaProps { line: Some(LineSpacing::Exact(400)), space_before: Some(0), space_after: Some(0), ..Default::default() };
    if page {
        Arc::make_mut(&mut doc.final_section).page_borders = Some(PageBorders { borders, ..Default::default() });
    } else {
        props.borders = Some(borders);
    }
    doc.body = ["One", "Two"].map(|t| {
        let mut p = Paragraph::new(t, Arc::default());
        p.props = props.clone();
        Block::para(p)
    }).into();
    Engine::new().layout(&doc)
}

/// The long horizontal strokes from the top one, as (x, y, height).
fn strokes(l: &DocLayout) -> Vec<(f32, f32, f32)> {
    let mut v: Vec<_> = l.pages[0].items.iter().filter_map(|i| match i {
        Item::Line { x, y, w, h, .. } if *w > 100.0 => Some((*x, *y, *h)),
        _ => None,
    }).collect();
    v.sort_by(|a, b| a.1.total_cmp(&b.1));
    let (x, y) = (v[0].0, v[0].1);
    v.into_iter().map(|s| (s.0 - x, s.1 - y, s.2)).collect()
}

#[test]
fn two_strokes_make_two_boxes() {
    // Two 20pt lines, each with 4pt from the borders above and below.
    assert_eq!(
        strokes(&layout(BorderStyle::ThinThickSmallGap, 24, false)),
        [(0.0, 0.0, 3.0), (3.75, 3.75, 0.75), (3.75, 32.5, 3.0), (3.75, 36.25, 0.75), (3.75, 65.0, 3.0), (0.0, 68.75, 0.75)]
    );
    let page = strokes(&layout(BorderStyle::Double, 24, true));
    assert_eq!(page[..2], [(0.0, 0.0, 3.0), (6.0, 6.0, 3.0)]);
    assert_eq!((page[2].0, page[3].0, page[3].1 - page[2].1), (6.0, 0.0, 6.0));
}

#[test]
fn dashed_lines_have_solid_corners() {
    let l = layout(BorderStyle::Dashed, 24, false);
    let solid: Vec<_> = l.pages[0].items.iter().filter(|i| matches!(i, Item::Line { style: BorderStyle::Single, .. })).collect();
    assert!(solid.iter().all(|i| matches!(i, Item::Line { w, h, .. } if *w == 3.0 && *h == 3.0)), "{solid:?}");
    // The four corners and the two ends of the line between.
    assert_eq!(solid.len(), 6);
    let pieces = dashes(0.0, 0.0, 100.0, 3.0, BorderStyle::Dashed);
    assert_eq!(pieces[..2], [(0.0, 0.0, 9.0, 3.0), (12.0, 0.0, 9.0, 3.0)]);
}
