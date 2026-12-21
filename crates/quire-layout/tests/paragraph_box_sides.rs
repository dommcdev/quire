//! Word draws a paragraph's side borders 1.5pt further from the text than their spacing says, and
//! its shading that much wider; in a text frame the box also fills the frame's height, and text
//! wrapped around the frame starts at the box's edge.

use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

/// A body whose first paragraph has a half-point box, 1pt from the text, 150pt wide from x 122
/// (as a text frame when `frame` is given), then wrapping text.
fn layout(frame: Option<&str>) -> DocLayout {
    let mut e = Editor::new(Document::default());
    e.type_text("Frame");
    e.enter();
    e.type_text(&"Body text words here. ".repeat(60));
    let mut d = e.doc;
    let Block::Para(p) = &mut d.body[0] else { panic!() };
    let p = Arc::make_mut(p);
    let line = Some(Border { style: BorderStyle::Single, size: 4, space: 1, color: Color::Auto });
    p.props.borders = Some(Borders { top: line, bottom: line, left: line, right: line, ..Default::default() });
    p.props.space_after = Some(0);
    match frame {
        Some(f) => p.props.extra = Some(f.into()),
        None => (p.props.indent_left, p.props.indent_right) = (Some(1000), Some(5360)),
    }
    Engine::new().layout(&d)
}

/// The box drawn by the page's border lines: left, top, right, bottom.
fn outline(l: &DocLayout) -> [f32; 4] {
    l.pages[0].items.iter().fold([f32::MAX, f32::MAX, 0.0, 0.0], |b, it| match it {
        Item::Line { x, y, w, h, .. } => [b[0].min(*x), b[1].min(*y), b[2].max(x + w), b[3].max(y + h)],
        _ => b,
    })
}

#[test]
fn side_borders_keep_extra_room() {
    // Word: 119.2 to 275.0 around text from 122 to 272.
    let [x0, _, x1, _] = outline(&layout(None));
    assert!((x0 - 119.0).abs() < 0.1 && (x1 - 275.0).abs() < 0.1, "{x0} {x1}");
}

#[test]
fn a_text_frames_box_fills_its_least_height() {
    let l = layout(Some(r#"<w:framePr w:w="3000" w:h="2000" w:wrap="around" w:vAnchor="text" w:hAnchor="margin" w:x="1000" w:y="1"/>"#));
    // Word: 72.1 to 172.1 down, 119.1 to 274.8 across, and the text beside it starts at 275.0.
    let [x0, y0, x1, y1] = outline(&l);
    assert!((x0 - 119.0).abs() < 0.1 && (x1 - 275.0).abs() < 0.1, "{x0} {x1}");
    assert!((y0 - 72.05).abs() < 0.1 && (y1 - 172.05).abs() < 0.1, "{y0} {y1}");
    let beside = l.pages[0]
        .items
        .iter()
        .filter_map(|it| match it {
            Item::Para(pp) if pp.layout.lines.len() > 1 => Some(pp),
            _ => None,
        })
        .flat_map(|pp| pp.layout.frags.iter().map(|f| pp.x + f.x))
        .filter(|x| *x > 200.0)
        .fold(f32::MAX, f32::min);
    assert!((beside - 275.0).abs() < 0.1, "{beside}");
}
