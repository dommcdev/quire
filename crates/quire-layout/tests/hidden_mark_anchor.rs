use quire_layout::*;
use quire_model::*;
use std::sync::Arc;

#[test]
fn hidden_mark_joins_text_beside_floating_anchor() {
    let mut p = Paragraph::new("", Arc::default());
    Arc::make_mut(&mut p.mark).hidden = Some(true);
    let anchor = Anchor { wrap: Wrap::Square, rel_x: AnchorRel::Margin, x: -71755, dist: [0, 0, 114300, 114300], ..Default::default() };
    let image = Image { media: "".into(), cx: 2735580, cy: 508000, alt: None, crop: [0.0; 4], adjust: Default::default(), anchor: Some(anchor), source_xml: None };
    p.insert_object(0, Inline::Image(image), &Arc::default());
    let doc = Document { body: vec![Block::para(p), Block::para(Paragraph::new("Text", Arc::default()))], ..Default::default() };
    let layout = Engine::new().layout(&doc);
    let pos = |i| Pos { story: Story::Body, path: [i].into_iter().collect(), offset: 0 };
    let (_, _, y, _) = layout.caret(&pos(0), None).unwrap();
    let (_, x, next_y, _) = layout.caret(&pos(1), None).unwrap();
    // Word 14 and 15: no intervening line, text begins at the right wrap edge.
    assert_eq!(next_y, y);
    assert!((x - 290.81).abs() < 0.2, "{x}");
}
