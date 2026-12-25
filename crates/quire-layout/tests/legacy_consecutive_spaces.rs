use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

#[test]
fn consecutive_spaces_keep_their_width_on_squeezed_east_asian_lines() {
    let mut engine = Engine::new();
    for mode in [11, 14] {
        let mut doc = Document::default();
        doc.body.clear();
        let settings = Arc::make_mut(&mut doc.settings);
        settings.compat_mode = mode;
        settings.compress_punctuation = true;
        settings.balance_double_byte = true;
        let name = || Some(FontRef::Name("SimSun".into()));
        let fonts = Fonts {
            ascii: name(),
            h_ansi: name(),
            east_asia: name(),
            ..Default::default()
        };
        Arc::make_mut(&mut doc.styles).default_chars.fonts = fonts.clone();
        let props = Arc::new(CharProps {
            fonts,
            size: Some(24),
            east_asian_lang: Some("zh-CN".into()),
            ..Default::default()
        });
        let s = &doc.final_section;
        let room = s.page_w - s.margin_left - s.margin_right;
        // Word fits ten 12pt ideographs and eight 6pt spaces in 168pt, but wraps
        // the last ideograph at 166pt. Between Latin words the same spaces can't
        // absorb even the 3pt script gap, while a single space can.
        for (text, width) in [
            ("一二        三四五六七八九十", 168),
            ("一二        三四五六七八九十", 166),
            ("aa        bb五六七八九十", 144),
            ("aa bb五六七八九十", 102),
        ] {
            let mut p = Paragraph::new(text, props.clone());
            p.props = ParaProps {
                align: Some(Align::Justify),
                indent_right: Some(room - width * 20),
                ..Default::default()
            };
            doc.body.push(Block::para(p));
        }
        let layout = engine.layout(&doc);
        let lines: Vec<_> = layout.pages[0]
            .items
            .iter()
            .filter_map(|i| match i {
                Item::Para(p) => Some(p.layout.lines.len()),
                _ => None,
            })
            .collect();
        assert_eq!(lines, [1, 2, 2, 1]);
    }
}
