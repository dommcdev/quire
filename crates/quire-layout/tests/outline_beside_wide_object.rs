//! Text pushed below an object across the whole width starts right below it, also when a picture
//! wrapped through its outline stands beside that object (measured in Word).
use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

#[test]
fn text_starts_right_below_the_wide_object() {
    let pt = |v: i64| v * 12_700;
    let baseline = |wrap: Wrap| {
        let mut p = Paragraph::new("text", Arc::default());
        let outline = Some(vec![(0, 0), (21_600, 0), (21_600, 21_600), (0, 21_600)]);
        for (wrap, x, w, h, wrap_polygon) in [(Wrap::TopBottom, 0, 400, 50, None), (wrap, 440, 60, 47, outline)] {
            let anchor = Anchor { wrap, rel_x: AnchorRel::Margin, rel_y: AnchorRel::Margin, x: pt(x), wrap_polygon, ..Default::default() };
            p.insert_object(0, Inline::Image(Image { media: "".into(), cx: pt(w), cy: pt(h), alt: None, crop: [0.0; 4], adjust: Default::default(), anchor: Some(anchor), source_xml: None }), &Arc::default());
        }
        let l = Engine::new().layout(&Document { body: vec![Block::para(p)], ..Default::default() });
        l.pages[0].items.iter().find_map(|i| if let Item::Para(p) = i {
            let l = &p.layout.lines[0];
            Some(p.oy + l.top + l.baseline)
        } else { None }).unwrap()
    };
    let y = baseline(Wrap::Through);
    assert_eq!(y, baseline(Wrap::Square));
    assert!(y > 130.0, "{y}");
}
