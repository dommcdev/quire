//! A picture nearer to lying on its side takes the room of its box turned a quarter, in line,
//! aligned and with text around it (measured in Word).

use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

/// A 60×30pt picture before "b".
fn page(on_side: bool, anchor: Option<Anchor>) -> DocLayout {
    let adjust = ImageAdjust { rot: 90.0, on_side, ..Default::default() };
    let img = Image { media: "".into(), cx: 60 * 12_700, cy: 30 * 12_700, alt: None, crop: [0.0; 4], adjust, anchor, source_xml: None };
    let mut p = Paragraph::new("b", Arc::default());
    p.insert_object(0, Inline::Image(img), &Arc::default());
    Engine::new().layout(&Document { body: vec![Block::para(p)], ..Default::default() })
}

fn para(l: &DocLayout) -> &ParaPlace {
    l.pages[0].items.iter().find_map(|i| if let Item::Para(p) = i { Some(p) } else { None }).unwrap()
}

#[test]
fn an_inline_picture_on_its_side_swaps_its_line_box() {
    let (up, side) = (page(false, None), page(true, None));
    let text = |l: &DocLayout| para(l).layout.frags.iter().find(|f| f.bytes.end > 3).unwrap().x;
    assert!((text(&up) - text(&side) - 30.0).abs() < 0.1);
    assert!((para(&side).layout.lines[0].height - para(&up).layout.lines[0].height - 30.0).abs() < 0.1);
    // The box inside is its own, about the same centre.
    let a = ImageAdjust { on_side: true, pad: [4.0, 8.0, 12.0, 16.0], ..Default::default() };
    assert_eq!(a.room(60.0, 30.0), [-11.0, 23.0, -3.0, 31.0]);
    assert_eq!(a.inset(0.0, 0.0, 46.0, 84.0), (-11.0, 23.0, 60.0, 30.0));
}

#[test]
fn a_floating_picture_on_its_side_is_aligned_by_that_box() {
    let x = |on_side, align_x| {
        let l = page(on_side, Some(Anchor { align_x, x: 100 * 12_700, wrap: Wrap::None, ..Default::default() }));
        l.pages[0].items.iter().find_map(|i| if let Item::Image { x, .. } = i { Some(*x) } else { None }).unwrap()
    };
    assert!((x(false, Some(PosAlign::End)) - 480.0).abs() < 0.1);
    // (Drawn 510–540 once turned.)
    assert!((x(true, Some(PosAlign::End)) - 495.0).abs() < 0.1);
    assert_eq!(x(true, None), x(false, None));
}
