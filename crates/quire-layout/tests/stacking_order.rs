//! Floating objects are drawn in the order of their heights (measured in Word).
use std::sync::Arc;

use quire_layout::{Engine, Item};
use quire_model::*;

fn object(name: &str, height: u32, behind: bool, wrap: Wrap) -> Inline {
    let anchor = Anchor { wrap, behind, height, rel_x: AnchorRel::Page, rel_y: AnchorRel::Page, ..Default::default() };
    Inline::Image(Image { media: name.into(), cx: 914_400, cy: 914_400, alt: None, crop: [0.0; 4], adjust: ImageAdjust::default(), anchor: Some(anchor), source_xml: None })
}

/// The objects as they're drawn, from the lowest, and whether they're over the text.
fn drawn(compat: u8, objects: Vec<Inline>) -> Vec<(String, bool)> {
    let mut p = Paragraph::default();
    for (i, o) in objects.into_iter().enumerate() {
        p.insert_object(i * OBJ.len_utf8(), o, &Arc::default());
    }
    let mut doc = Document { body: vec![Block::para(p)], ..Default::default() };
    Arc::make_mut(&mut doc.settings).compat_mode = compat;
    let out = Engine::new().layout(&doc);
    let list = |over: bool| out.pages[0].items.iter().filter_map(move |i| if let Item::Image { media, front, .. } = i { (*front == over).then(|| (media.to_string(), over)) } else { None });
    list(false).chain(list(true)).collect()
}

fn names(v: &[(String, bool)]) -> Vec<&str> {
    v.iter().map(|(n, _)| n.as_str()).collect()
}

#[test]
fn heights_order_objects_and_ties_keep_the_documents_order() {
    let h = Anchor::drawing_height;
    let v = drawn(15, vec![object("a", h(900), false, Wrap::None), object("b", h(800), false, Wrap::Square), object("c", h(900), false, Wrap::None), object("d", h(999), true, Wrap::None)]);
    assert_eq!(names(&v), ["d", "b", "a", "c"]);
    assert_eq!(v.iter().map(|o| o.1).collect::<Vec<_>>(), [false, true, true, true]);
}

#[test]
fn a_wrapped_drawing_is_behind_text_only_before_word_2013() {
    let wrapped = |compat, height| drawn(compat, vec![object("a", height, true, Wrap::Square)])[0].1;
    assert!(wrapped(15, Anchor::drawing_height(900)));
    assert!(!wrapped(14, Anchor::drawing_height(900)));
    assert!(!wrapped(15, Anchor::vml_height(-900)));
}

#[test]
fn heights_of_drawings_and_vml_shapes() {
    let (d, v) = (Anchor::drawing_height, Anchor::vml_height);
    assert!(d(3) > d(2));
    assert!(d(0) == d(1) && d(1) == d(503_316_479) && d(1) == d(u32::MAX));
    assert!(v(900) < d(900) && d(900) < v(901));
    // Too high starts over.
    assert!(v(503_316_480) < v(1) && v(2_147_483_647) == v(134_217_727));
    // Behind the text.
    assert!(v(-900) < v(-800) && v(-900) < d(503_316_480 - 900) && d(503_316_480 - 901) < v(-900));
}
