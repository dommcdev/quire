use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

#[test]
fn shadowed_stars_share_page_corners() {
    // Letter, 24 pt from the page edge. Counts measured in Word modes 14 and 15.
    for (size, all, count) in [(8, true, 316), (12, true, 210), (18, true, 140), (24, true, 102), (12, false, 50)] {
        let mut doc = Document::default();
        let section = Arc::make_mut(&mut doc.final_section);
        (section.page_w, section.page_h) = (12240, 15840);
        let b = Border { style: BorderStyle::parse("starsShadowed"), size, space: 24, color: Color::Auto };
        let side = all.then_some(b);
        section.page_borders = Some(PageBorders {
            borders: Borders { top: Some(b), left: side, bottom: side, right: side, ..Default::default() },
            offset_from: PageBorderOffset::Page,
            ..Default::default()
        });
        let layout = Engine::new().layout(&doc);
        let stars: Vec<_> = layout.pages[0].items.iter().filter_map(|item| match item {
            Item::Shape { x, y, w, h, .. } => Some((*x, *y, *w, *h)),
            _ => None,
        }).collect();
        assert_eq!(stars.len(), count);
        assert_eq!(stars[0], (if all { 24.0 } else { 0.0 }, 24.0, size as f32, size as f32));
    }
}
