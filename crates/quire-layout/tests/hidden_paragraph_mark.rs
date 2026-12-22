use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

#[test]
fn hidden_mark_joins_text_and_keeps_source_positions() {
    // Word: Alpha at x=108.02, both words on the same baseline (86.68 pt).
    let mut a = Paragraph::new("Alpha", Arc::default());
    a.props.indent_left = Some(720);
    Arc::make_mut(&mut a.mark).hidden = Some(true);
    let mut b = Paragraph::new(" Beta", Arc::default());
    b.props.indent_left = Some(1440);
    let doc = Document {
        body: vec![Block::para(a), Block::para(b)],
        ..Default::default()
    };
    let layout = Engine::new().layout(&doc);
    let pos = |i, offset| Pos {
        story: Story::Body,
        path: [i].into_iter().collect(),
        offset,
    };
    let (_, x, y, _) = layout.caret(&pos(0, 0), None).unwrap();
    let (_, bx, by, h) = layout.caret(&pos(1, 1), None).unwrap();
    assert!((x - 108.02).abs() < 0.1);
    assert_eq!(y, by);
    assert_eq!(layout.hit(0, bx, by + h / 2.0, false), Some(pos(1, 1)));
}
