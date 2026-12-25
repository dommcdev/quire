//! Word takes space from full-width curly quotes like other East Asian brackets.
use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

#[test]
fn full_width_quotes_give_up_space() {
    let mut engine = Engine::new();
    for mode in [12, 14, 15] {
        let mut doc = Document::default();
        let settings = Arc::make_mut(&mut doc.settings);
        (settings.compat_mode, settings.compress_punctuation) = (mode, true);
        let name = Some(FontRef::Name("SimSun".into()));
        let fonts = Fonts { ascii: name.clone(), h_ansi: name.clone(), east_asia: name, ..Default::default() };
        Arc::make_mut(&mut doc.styles).default_chars.fonts = fonts.clone();
        let props = Arc::new(CharProps { fonts, size: Some(28), east_asian_hint: Some(true), east_asian_lang: Some("zh-CN".into()), ..Default::default() });
        let s = &doc.final_section;
        doc.body = ['“', '”', '‘', '’'].map(|quote| {
            let mut p = Paragraph::new(&format!("甲甲甲{quote}甲甲甲甲甲甲尾"), props.clone());
            p.props.indent_right = Some(s.page_w - s.margin_left - s.margin_right - 135 * 20);
            p.props.align = Some(Align::Justify);
            Block::para(p)
        }).into();
        let layout = engine.layout(&doc);
        for item in &layout.pages[0].items {
            if let Item::Para(p) = item {
                // Ten 14pt characters in 135pt, leaving the eleventh for line two.
                assert_eq!(p.layout.lines[0].clusters.end, 10, "mode {mode}");
            }
        }
    }
}
