use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

fn tiles(size: u16, [w, h]: [u32; 2]) -> Vec<[f32; 4]> {
    let mut doc = Document::default();
    let section = Arc::make_mut(&mut doc.final_section);
    (section.page_w, section.page_h) = (w as _, h as _);
    let b = Some(Border { style: BorderStyle::parse("balloons3Colors"), size, space: 24, color: Color::Auto });
    section.page_borders = Some(PageBorders {
        borders: Borders { top: b, left: b, bottom: b, right: b, ..Default::default() },
        offset_from: PageBorderOffset::Page,
        ..Default::default()
    });
    let layout = Engine::new().layout(&doc);
    let items = layout.pages[0].items.iter();
    items.filter_map(|item| match item {
        Item::Shape { x, y, w, h, drawing, .. } => {
            // Every path of the picture can be read and has something to draw.
            assert!(drawing.parts.iter().all(|p| quire_layout::geom::part_paths(p, *w, *h).iter().any(|c| !c.is_empty())));
            Some([*x, *y, *w, *h])
        }
        _ => None,
    }).collect()
}

/// Corners are square; the pictures between them are stretched along their side to fill it.
#[test]
fn balloons_fill_the_sides() {
    // Letter and A4, 24 pt from the page edge. Counts and places measured in Word.
    for (size, page, count) in [(8, [12240, 15840], 316), (24, [12240, 15840], 102), (31, [12240, 15840], 78), (31, [11906, 16838], 80)] {
        assert_eq!(tiles(size, page).len(), count, "{size} pt");
    }
    let a4 = tiles(31, [11906, 16838]);
    // Word rounds each to whole dots, up to 0.17 pt off an even spacing.
    let near = |a: f32, b: f32| (a - b).abs() < 0.2;
    for x in [24.0, 54.96, 87.264, 119.54, 508.06, 540.46] {
        assert!(a4.iter().any(|t| near(t[0], x) && t[1] == 24.0), "none at x {x}");
    }
    for y in [54.96, 86.784, 118.58, 755.136] {
        assert!(a4.iter().any(|t| near(t[1], y) && t[0] == 24.0), "none at y {y}");
    }
}
