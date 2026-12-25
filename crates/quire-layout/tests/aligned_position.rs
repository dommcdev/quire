use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

#[test]
fn positioning_moves_text_after_font_alignment() {
    let mut doc = Document::default();
    let chars = |position| {
        Arc::new(CharProps {
            fonts: Fonts::all("Arial"),
            size: Some(24),
            position: Some(position),
            ..Default::default()
        })
    };
    doc.body = [
        TextAlignment::Top,
        TextAlignment::Center,
        TextAlignment::Bottom,
    ]
    .map(|align| {
        let mut p = Paragraph::new("Down ", chars(-4));
        p.insert_str(p.len(), "Normal", &chars(0));
        p.props.text_alignment = Some(align);
        p.props.line = Some(LineSpacing::Multiple(1.0));
        Block::para(p)
    })
    .into();
    let mut lowered = Paragraph::new("Lowered", chars(-4));
    lowered.props.text_alignment = Some(TextAlignment::Top);
    lowered.props.line = Some(LineSpacing::Multiple(1.0));
    doc.body.push(Block::para(lowered));
    let layout = Engine::new().layout(&doc);
    let mut paras = layout.pages[0].items.iter().filter_map(|item| match item {
        Item::Para(p) => Some(p),
        _ => None,
    });
    for _ in 0..3 {
        let p = paras.next().unwrap();
        let l = &p.layout;
        // Word 11/14/15: 12 pt Arial lowered 2 pt beside unshifted Arial
        // takes 15.8 pt, with the two baselines still 2 pt apart.
        assert!((l.lines[0].height - 15.8).abs() < 0.1);
        assert!((l.frags[0].rise - l.frags.last().unwrap().rise).abs() < 0.01);
    }
    // With every letter lowered, 0.4 pt of external leading is available.
    let line = &paras.next().unwrap().layout.lines[0];
    assert!((line.height - 15.4).abs() < 0.1, "{}", line.height);
}
