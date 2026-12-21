use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

#[test]
fn bottom_margin_offset_starts_at_bottom_of_text_area() {
    let mut doc = Document::default();
    let section = Arc::make_mut(&mut doc.final_section);
    section.page_h = 15840;
    section.margin_bottom = 1134;
    let image = Image {
        media: "word/media/box.png".into(),
        cx: 3600450,
        cy: 3600450,
        alt: None,
        crop: [0.0; 4],
        adjust: ImageAdjust::default(),
        anchor: Some(Anchor {
            wrap: Wrap::None,
            rel_y: AnchorRel::EndMargin,
            y: -3959225,
            ..Default::default()
        }),
        source_xml: None,
    };
    let mut p = Paragraph::new("", Arc::default());
    p.insert_object(0, Inline::Image(image), &Arc::default());
    doc.body = vec![Block::Para(Arc::new(p))];
    let layout = Engine::new().layout(&doc);
    // Word: 792 pt page, 56.7 pt bottom margin and a -311.75 pt offset.
    assert!(layout.pages[0]
        .items
        .iter()
        .any(|item| { matches!(item, Item::Image { y, .. } if (*y - 423.55).abs() < 0.05) }));
}
