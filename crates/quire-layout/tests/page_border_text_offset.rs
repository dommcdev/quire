//! Page borders measured from the text leave their spacing between the text area and the line, so
//! the line's own width goes outside it (measured in Word: 42.55pt top margin, 24pt space, 4.5pt
//! line drawn from 14.6 to 19.0pt; 85.05pt left margin, 20pt space, 6pt line from 59.0 to 65.0pt).

use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

#[test]
fn text_offset_page_borders_sit_outside_their_spacing() {
    let mut d = Document { body: vec![Block::para(Paragraph::new("Text", Arc::default()))], ..Default::default() };
    let s = Arc::make_mut(&mut d.final_section);
    (s.page_w, s.page_h) = (11906, 16838);
    (s.margin_top, s.margin_left, s.margin_bottom, s.margin_right) = (851, 1701, 1134, 2268);
    let edge = |size, space| Some(Border { style: BorderStyle::Single, size, space, color: Color::Auto });
    s.page_borders = Some(PageBorders {
        borders: Borders { top: edge(36, 24), left: edge(48, 20), bottom: edge(8, 16), right: edge(24, 12), ..Default::default() },
        offset_from: PageBorderOffset::Text,
        ..Default::default()
    });
    let l = Engine::new().layout(&d);
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, 0f32, 0f32);
    for i in &l.pages[0].items {
        if let Item::Line { x, y, w, h, .. } = i {
            (x0, y0, x1, y1) = (x0.min(*x), y0.min(*y), x1.max(x + w), y1.max(y + h));
        }
    }
    // Word's PDF, which snaps the edges by up to half a point; the thinnest line here that would be
    // on the wrong side is 1pt.
    for (got, want) in [(x0, 59.0), (y0, 14.59), (x1, 496.45), (y1, 801.84)] {
        assert!((got - want).abs() < 0.6, "{got} vs {want}");
    }
}
