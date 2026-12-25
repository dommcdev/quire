use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

#[test]
fn position_shifts_the_picture_about_the_text_baseline() {
    let mut engine = Engine::new();
    for mode in [12, 15] {
        let mut doc = Document::default();
        Arc::make_mut(&mut doc.settings).compat_mode = mode;
        // Word: with a 30pt picture lowered 6pt the text baseline moves up
        // 6pt; the picture stays put, and extends 6pt below the text baseline.
        for position in [0, -12, 6] {
            let mut p = Paragraph::new("Mark", Arc::new(CharProps { size: Some(24), ..Default::default() }));
            p.props.line = Some(LineSpacing::Multiple(1.0));
            let img = Image { media: "x.png".into(), cx: 381000, cy: 381000, alt: None, crop: [0.0; 4], adjust: Default::default(), anchor: None, source_xml: None };
            p.insert_object(0, Inline::Image(img), &Arc::new(CharProps { position: Some(position), ..Default::default() }));
            doc.body = vec![Block::para(p)];
            let l = engine.layout(&doc);
            let pl = l.pages[0].items.iter().find_map(|i| if let Item::Para(p) = i { Some(&p.layout) } else { None }).unwrap();
            let line = &pl.lines[0];
            let rise = position as f32 / 2.0;
            assert_eq!(pl.objs[0].rise, rise);
            assert!((line.baseline - 30.0 - rise).abs() < 0.1, "{}", line.baseline);
            if position == -12 {
                assert!((line.height - 30.0).abs() < 0.1);
            }
        }
    }
}
