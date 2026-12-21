//! Shadowed borders (`w:shadow`), measured in Word with 3pt red lines 4pt from the text on Letter
//! paper with 1in margins: the shadow is black, as wide as the line, right of and below the box. In
//! a paragraph it also takes its width above and below; page borders measured from the page move in
//! by it, those measured from the text don't.

use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

const RED: Rgb = Rgb(0xFF0000);

fn borders(space: u16, shadow: bool) -> Borders {
    let e = Some(Border { style: BorderStyle::Single, size: 24, space, color: Color::Rgb(RED) });
    Borders { top: e, left: e, bottom: e, right: e, shadow, ..Default::default() }
}

/// The boxes `[x0, y0, x1, y1]` the first page's red and black lines fill, and its paragraphs' tops.
fn layout(d: &Document) -> ([[f32; 4]; 2], Vec<f32>) {
    let l = Engine::new().layout(d);
    let mut boxes = [[f32::MAX, f32::MAX, 0.0, 0.0]; 2];
    let mut paras = Vec::new();
    for i in &l.pages[0].items {
        match i {
            Item::Line { x, y, w, h, color, .. } => {
                let b = &mut boxes[(*color != RED) as usize];
                *b = [b[0].min(*x), b[1].min(*y), b[2].max(x + w), b[3].max(y + h)];
            }
            Item::Para(p) => paras.push(p.line_top(0)),
            _ => {}
        }
    }
    (boxes, paras)
}

fn close(got: [f32; 4], want: [f32; 4]) {
    assert!(got.iter().zip(want).all(|(g, w)| (g - w).abs() < 0.2), "{got:?} vs {want:?}");
}

#[test]
fn paragraph_shadow_draws_right_and_below_and_takes_room() {
    let doc = |shadow| {
        let mut body: Vec<Paragraph> = ["A", "B", "C"].map(|t| Paragraph::new(t, Arc::default())).into();
        body[1].props.borders = Some(borders(4, shadow));
        let mut d = Document { body: body.into_iter().map(Block::para).collect(), ..Default::default() };
        let s = Arc::make_mut(&mut d.final_section);
        (s.page_w, s.page_h) = (12240, 15840);
        (s.margin_top, s.margin_left, s.margin_bottom, s.margin_right) = (1440, 1440, 1440, 1440);
        layout(&d)
    };
    let ([plain, _], p) = doc(false);
    let ([red, black], q) = doc(true);
    // Word: the text after a 3pt shadowed box's top line starts 3pt lower, the next one 6pt.
    close([q[0] - p[0], q[1] - p[1], q[2] - p[2], 0.0], [0.0, 3.0, 6.0, 0.0]);
    close(red, [plain[0], plain[1] + 3.0, plain[2], plain[3] + 3.0]);
    close(black, [red[0] + 3.0, red[1] + 3.0, red[2] + 3.0, red[3] + 3.0]);
}

#[test]
fn page_border_shadow_stays_inside_its_distance_from_the_page() {
    let doc = |offset_from, space| {
        let mut d = Document { body: vec![Block::para(Paragraph::new("A", Arc::default()))], ..Default::default() };
        let s = Arc::make_mut(&mut d.final_section);
        (s.page_w, s.page_h) = (12240, 15840);
        (s.margin_top, s.margin_left, s.margin_bottom, s.margin_right) = (1440, 1440, 1440, 1440);
        s.page_borders = Some(PageBorders { borders: borders(space, true), offset_from, ..Default::default() });
        layout(&d).0
    };
    let [red, black] = doc(PageBorderOffset::Page, 24);
    close(red, [27.0, 27.0, 585.1, 765.1]);
    close(black, [30.0, 30.0, 588.1, 768.1]);
    let [red, black] = doc(PageBorderOffset::Text, 4);
    close(red, [65.0, 65.0, 547.0, 727.0]);
    close(black, [68.0, 68.0, 550.0, 730.0]);
}
