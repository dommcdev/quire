use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

#[test]
fn word_wraps_at_fractional_twip_overflow() {
    let mut engine = Engine::new();
    for mode in [11, 15] {
        let mut doc = Document::default();
        Arc::make_mut(&mut doc.settings).compat_mode = mode;
        let s = &doc.final_section;
        let full = s.page_w - s.margin_left - s.margin_right;
        doc.body.clear();
        for (size, text, width) in [
            // Word's first fitting width for Arial 12 pt is 921 twips.
            (24, "WAVE Z", 920),
            (24, "WAVE Z", 921),
            // Word wraps at 3/1024 twip overflow and fits at 2/1024.
            (29, "ZUqWxMJWFb Z", 2223),
            (23, "@9HyVrChJU Z", 1652),
        ] {
            let mut p = Paragraph::new(
                text,
                Arc::new(CharProps {
                    fonts: Fonts::all("Arial"),
                    size: Some(size),
                    kern: Some(0),
                    ..Default::default()
                }),
            );
            p.props.indent_right = Some(full - width);
            doc.body.push(Block::para(p));
        }
        let layout = engine.layout(&doc);
        let counts: Vec<_> = layout.pages[0]
            .items
            .iter()
            .filter_map(|item| match item {
                Item::Para(p) => Some(p.layout.lines.len()),
                _ => None,
            })
            .collect();
        assert_eq!(counts, [2, 1, 2, 1], "mode {mode}");
    }
}
