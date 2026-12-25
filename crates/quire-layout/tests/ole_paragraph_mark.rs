use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

#[test]
fn legacy_word_wraps_the_mark_after_a_full_width_ole_object() {
    // Word on Letter with 1-inch margins: 467 pt fits; at 468 and 500 pt the
    // following baseline moves down one mark line (14.04 pt for Calibri 12).
    let mut engine = Engine::new();
    for mode in [11, 12, 14, 15] {
        for width in [467, 468, 500] {
            let xml = r#"<w:object><o:OLEObject ProgID="Excel.Sheet.12" ShapeID="s1" ObjectID="_1" r:id="rId2"/></w:object>"#;
            let image = Image {
                media: "preview".into(),
                cx: width * 12_700,
                cy: 254_000,
                alt: None,
                crop: [0.0; 4],
                adjust: Default::default(),
                anchor: None,
                source_xml: Some(xml.into()),
            };
            let mut p = Paragraph::new("", Arc::default());
            p.insert_object(0, Inline::Image(image), &Default::default());
            let mut doc = Document {
                body: vec![Block::para(p)].into(),
                ..Default::default()
            };
            Arc::make_mut(&mut doc.settings).compat_mode = mode;
            let layout = engine.layout(&doc);
            let lines = layout.pages[0].items.iter().find_map(|i| match i {
                Item::Para(p) => Some(p.layout.lines.len()),
                _ => None,
            });
            assert_eq!(
                lines,
                Some(if mode < 15 && width >= 468 { 2 } else { 1 }),
                "mode {mode}, width {width}"
            );
        }
    }
}
