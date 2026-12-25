use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

#[test]
fn cjk_lines_can_end_after_closing_quotes_and_before_opening_quotes() {
    // Word fits five 12pt characters on a 63pt line, including a closing
    // quote even when a full-width parenthesis follows it.
    let mut engine = Engine::new();
    for mode in [11, 14, 15] {
        for text in [
            "甲乙丙丁”（天地）",
            "甲乙丙丁’天地",
            "甲乙丙丁天“天地”",
            "甲乙丙丁天‘天地’",
        ] {
            let mut doc = Document::default();
            Arc::make_mut(&mut doc.settings).compat_mode = mode;
            let sect = &doc.final_section;
            let mut p = Paragraph::new(
                text,
                Arc::new(CharProps {
                    fonts: Fonts::all("SimSun"),
                    size: Some(24),
                    ..Default::default()
                }),
            );
            p.props.align = Some(Align::Justify);
            p.props.indent_right = Some(sect.page_w - sect.margin_left - sect.margin_right - 1260);
            doc.body = vec![Block::para(p)];
            let layout = engine.layout(&doc);
            let para = layout.pages[0]
                .items
                .iter()
                .find_map(|i| if let Item::Para(p) = i { Some(p) } else { None })
                .unwrap();
            assert_eq!(para.layout.lines[0].clusters.end, 5, "{mode} {text}");
        }
    }
}
