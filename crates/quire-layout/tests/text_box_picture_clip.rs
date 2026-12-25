use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

#[test]
fn oversized_inline_picture_is_clipped_at_both_insets_and_bottom() {
    // Word modes 11, 14 and 15: a 250pt picture in a 200pt box shows 185.6pt
    // with the default margins, 150pt with 20pt left and 30pt right.
    let mut engine = Engine::new();
    for (left, right, height) in [(7.2, 7.2, 60), (20.0, 30.0, 60), (7.2, 7.2, 120)] {
        let mut inner = Paragraph::new("", Arc::default());
        let image = Image {
            media: "x.png".into(),
            cx: 250 * 12700,
            cy: height * 12700,
            alt: None,
            crop: [0.0; 4],
            adjust: Default::default(),
            anchor: None,
            source_xml: None,
        };
        inner.insert_object(0, Inline::Image(image), &Arc::default());
        let part = ShapePart {
            rect: [0.0, 0.0, 1.0, 1.0],
            rot: 0.0,
            flip_h: false,
            flip_v: false,
            geom: Geom::Preset("rect".into(), vec![]),
            fill: None,
            line: None,
            line_w: 0.0,
            image: None,
            text: vec![Block::para(inner)],
            insets: [left, 3.6, right, 3.6],
            v_align: VAlign::Top,
            fit_text: false,
            no_wrap: false,
            text_rot: 0.0,
            warp: None,
            effects: Default::default(),
        };
        let anchor = Some(Anchor {
            wrap: Wrap::None,
            ..Default::default()
        });
        let shape = Drawing {
            cx: 200 * 12700,
            cy: 100 * 12700,
            anchor,
            parts: vec![part],
            chart_data: None,
            pad: [0.0; 4],
            source_xml: "".into(),
        };
        let mut outer = Paragraph::new("", Arc::default());
        outer.insert_object(0, Inline::Shape(Arc::new(shape)), &Arc::default());
        let doc = Document {
            body: vec![Block::para(outer)],
            ..Default::default()
        };
        let layout = engine.layout(&doc);
        let item = layout.pages[0]
            .items
            .iter()
            .find(|it| matches!(it, Item::Shape { .. }))
            .unwrap();
        let Item::Shape {
            x, y, w, h, text, ..
        } = item
        else {
            unreachable!()
        };
        let [l, t, width, height_clip] = text[0].window([*x, *y, *w, *h]).unwrap();
        assert!((l - x - left).abs() < 0.01);
        assert!((width - (200.0 - left - right)).abs() < 0.01);
        if height == 120 {
            assert!((t + height_clip - y - 96.4).abs() < 0.01);
        }
    }
}
