use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

#[test]
fn double_spacing_uses_the_tallest_individual_font() {
    let mut doc = Document::default();
    let styles = Arc::make_mut(&mut doc.styles);
    styles.default_chars.fonts = Fonts::all("Arial");
    styles.default_chars.size = Some(24);
    styles.default_para.line = Some(LineSpacing::Multiple(2.0));
    doc.styles_changed();
    let mut p = Paragraph::new("Alpha", Arc::default());
    p.insert_str(
        p.len(),
        "Beta",
        &Arc::new(CharProps {
            fonts: Fonts::all("Calibri"),
            size: Some(22),
            ..Default::default()
        }),
    );
    doc.body = vec![Block::para(p)];
    let layout = Engine::new().layout(&doc);
    let line = layout.pages[0]
        .items
        .iter()
        .find_map(|item| match item {
            Item::Para(p) => p.layout.lines.first(),
            _ => None,
        })
        .unwrap();
    // Word: adding this line moves a 10 pt Arial baseline from 93.38 to 121.34.
    assert!((line.height - 27.96).abs() < 0.1, "{}", line.height);
}

#[test]
fn proportional_spacing_with_positioned_text() {
    let mut doc = Document::default();
    let styles = Arc::make_mut(&mut doc.styles);
    styles.default_chars.fonts = Fonts::all("Arial");
    styles.default_chars.size = Some(20);
    styles.default_para.line = Some(LineSpacing::Multiple(1.5));
    doc.styles_changed();
    doc.body.clear();
    for position in [-6, 0, 6] {
        let mut p = Paragraph::new("Alpha", Arc::default());
        p.insert_str(
            p.len(),
            "Beta",
            &Arc::new(CharProps {
                position: Some(position),
                ..Default::default()
            }),
        );
        doc.body.push(Block::para(p));
    }
    let layout = Engine::new().layout(&doc);
    let lines: Vec<_> = layout.pages[0]
        .items
        .iter()
        .filter_map(|item| match item {
            Item::Para(p) => p.layout.lines.first(),
            _ => None,
        })
        .collect();
    assert_eq!(lines.len(), 3);
    // Word mode 15: following Arial baseline at 113.66, 110.66, 113.66 pt
    // relative to an unraised first baseline of 93.38 pt.
    for (line, expected) in lines.iter().zip([20.28, 17.28, 20.28]) {
        assert!((line.height - expected).abs() < 0.1, "{}", line.height);
    }
}
