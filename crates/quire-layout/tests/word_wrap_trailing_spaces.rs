use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

#[test]
fn trailing_spaces_align_with_text_when_word_wrap_is_off() {
    // Five spaces in 14 pt Times New Roman: Word moves the text 17.52 pt or half of it.
    for (align, wrap, shift) in [(Align::Right, false, 17.52), (Align::Center, false, 8.76), (Align::Right, true, 0.0)] {
        let mut doc = Document::default();
        doc.body = ["Test", "Test     "].map(|text| {
            let mut p = Paragraph::new(text, Arc::new(CharProps { fonts: Fonts::all("Times New Roman"), size: Some(28), ..Default::default() }));
            p.props.word_wrap = Some(wrap);
            p.props.align = Some(align);
            Block::para(p)
        }).into();
        let layout = Engine::new().layout(&doc);
        let xs: Vec<_> = layout.pages[0].items.iter().filter_map(|it| match it {
            Item::Para(p) => Some(p.layout.frags[0].x),
            _ => None,
        }).collect();
        assert!((xs[0] - xs[1] - shift).abs() < 0.1, "{xs:?}");
    }
}
