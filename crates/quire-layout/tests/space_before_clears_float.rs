//! A paragraph's space before keeps clear of floating objects with its first line: below an object
//! it has that space again (measured in Word, modes 14 and 15 alike but for wrap polygons).
use std::sync::Arc;

use quire_layout::{Engine, Item};
use quire_model::*;

const EMU: f32 = 12_700.0;
const RECT: [(i32, i32); 5] = [(0, 0), (0, 21600), (21600, 21600), (21600, 0), (0, 0)];

/// The top of paragraph 2's text and its left edge: `before` its space, after a line at 72..84pt
/// with an object from `y` down, `h` tall, and `after` below it.
fn second(mode: u8, wrap: Wrap, [y, h, w]: [f32; 3], after: i32, before: i32) -> (f32, f32) {
    let mut doc = Document::default();
    Arc::make_mut(&mut doc.settings).compat_mode = mode;
    let para = |text: &str, before: i32, after: i32| {
        let mut p = Paragraph::new(text, Arc::default());
        p.props.line = Some(LineSpacing::Exact(240));
        p.props.space_before = Some(before * 20);
        p.props.space_after = Some(after * 20);
        p
    };
    let mut first = para("AA", 0, after);
    let anchor = Anchor {
        wrap,
        rel_x: AnchorRel::Column,
        rel_y: AnchorRel::Page,
        y: (y * EMU) as i64,
        dist: [0; 4],
        wrap_polygon: matches!(wrap, Wrap::Tight).then(|| RECT.to_vec()),
        ..Default::default()
    };
    let image = Image { media: "word/media/box.png".into(), cx: (w * EMU) as i64, cy: (h * EMU) as i64, alt: None, crop: [0.0; 4], adjust: ImageAdjust::default(), anchor: Some(anchor), source_xml: None };
    first.insert_object(2, Inline::Image(image), &Arc::default());
    doc.body = vec![Block::Para(Arc::new(first)), Block::Para(Arc::new(para("BB", before, 0)))];
    let layout = Engine::new().layout(&doc);
    let found = layout.pages[0].items.iter().find_map(|it| match it {
        Item::Para(pp) if pp.path.as_slice() == [1] => {
            let line = &pp.layout.lines[0];
            Some((pp.oy + line.top + line.gap, pp.x + line.left))
        }
        _ => None,
    });
    found.expect("paragraph placed")
}

#[track_caller]
fn near(got: (f32, f32), top: f32, left: f32) {
    assert!((got.0 - top).abs() < 0.2 && (got.1 - left).abs() < 0.2, "{got:?}, Word {top} {left}");
}

#[test]
fn space_before_is_kept_below_an_object() {
    for mode in [14, 15] {
        // The line would touch the object, or only the space above it.
        near(second(mode, Wrap::TopBottom, [90.0, 30.0, 468.0], 0, 10), 130.0, 72.0);
        near(second(mode, Wrap::TopBottom, [86.0, 20.0, 468.0], 0, 40), 146.0, 72.0);
        near(second(mode, Wrap::Square, [90.0, 30.0, 468.0], 0, 10), 130.0, 72.0);
        // Only what the space after above it doesn't cover.
        near(second(mode, Wrap::TopBottom, [95.0, 30.0, 468.0], 6, 10), 129.0, 72.0);
        // Clear of it.
        near(second(mode, Wrap::TopBottom, [106.0, 30.0, 468.0], 0, 10), 94.0, 72.0);
    }
}

#[test]
fn space_before_goes_beside_an_object() {
    for mode in [14, 15] {
        near(second(mode, Wrap::Square, [86.0, 20.0, 100.0], 0, 40), 124.0, 172.0);
    }
    // Before Word 2013 only the text keeps clear of a wrap polygon.
    near(second(14, Wrap::Tight, [86.0, 20.0, 100.0], 0, 40), 124.0, 72.0);
    near(second(15, Wrap::Tight, [86.0, 20.0, 100.0], 0, 40), 124.0, 172.0);
}
