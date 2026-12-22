use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

fn make_doc(compat_mode: u8, contextual: bool) -> Document {
    let mut doc = Document::default();
    Arc::make_mut(&mut doc.settings).compat_mode = compat_mode;
    let exact_12 = Some(LineSpacing::Exact(240));
    let mut p0 = Paragraph::new("Para0", Arc::default());
    p0.props.line = exact_12;
    p0.props.space_after = Some(0);
    p0.insert_object(
        p0.text.len(),
        Inline::Image(Image {
            media: "word/media/box.png".into(),
            cx: 949_960,
            cy: 629_285, // 49.55 pt
            alt: None,
            crop: [0.0; 4],
            adjust: ImageAdjust::default(),
            anchor: Some(Anchor {
                wrap: Wrap::TopBottom,
                rel_x: AnchorRel::Column,
                rel_y: AnchorRel::Paragraph,
                x: 164_465,
                y: 419_100, // 33 pt below P0 top -> 105..154.55 pt
                ..Default::default()
            }),
            source_xml: None,
        }),
        &Arc::default(),
    );
    let mut p1 = Paragraph::new("Para1", Arc::default());
    p1.props.line = exact_12;
    p1.props.space_after = Some(200); // 10 pt -> spans 96..106 pt, hitting 105 pt float
    p1.props.contextual_spacing = contextual.then_some(true);
    let mut p2 = Paragraph::new("Para2", Arc::default());
    p2.props.line = exact_12;
    p2.props.space_after = Some(0);
    p2.props.contextual_spacing = contextual.then_some(true);
    doc.body = vec![
        Block::Para(Arc::new(p0)),
        Block::Para(Arc::new(p1)),
        Block::Para(Arc::new(p2)),
    ];
    doc
}

fn para_top(layout: &quire_layout::DocLayout, idx: u32) -> f32 {
    layout.pages[0]
        .items
        .iter()
        .find_map(|it| match it {
            Item::Para(pp) if pp.path.as_slice() == [idx] => Some(pp.oy + pp.layout.lines[0].top + pp.layout.lines[0].gap),
            _ => None,
        })
        .expect("paragraph placed")
}

#[test]
fn pre_word_2013_float_wrap_includes_last_line_space_after() {
    // Word compatMode=14: P1 (top 84pt, height 12pt, after 10pt -> bottom 106pt) hits the
    // 105..154.55pt float through its space after and moves below it to 154.55pt.
    let l14 = Engine::new().layout(&make_doc(14, false));
    assert!((para_top(&l14, 1) - 154.55).abs() < 0.2, "compat 14 P1 top = {}", para_top(&l14, 1));
    assert!((para_top(&l14, 2) - 176.55).abs() < 0.2, "compat 14 P2 top = {}", para_top(&l14, 2));

    // Word compatMode=15: space after does not trigger float wrapping; P1 stays at 84pt.
    let l15 = Engine::new().layout(&make_doc(15, false));
    assert!((para_top(&l15, 1) - 84.0).abs() < 0.2, "compat 15 P1 top = {}", para_top(&l15, 1));
    assert!((para_top(&l15, 2) - 154.55).abs() < 0.2, "compat 15 P2 top = {}", para_top(&l15, 2));

    // Contextual spacing suppresses space after between same-style paragraphs in compatMode=14.
    let lctx = Engine::new().layout(&make_doc(14, true));
    assert!((para_top(&lctx, 1) - 84.0).abs() < 0.2, "contextual P1 top = {}", para_top(&lctx, 1));
}
