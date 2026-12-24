use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

fn fonts(ascii: &str, east_asia: &str) -> Fonts {
    let name = |n: &str| Some(FontRef::Name(n.into()));
    Fonts { ascii: name(ascii), h_ansi: name(ascii), east_asia: name(east_asia), ..Default::default() }
}

/// The first line of 12pt `text` in lines `width` points wide.
fn first_line(text: &str, width: f32, font: &str, default: &str, change: impl Fn(&mut Settings)) -> String {
    line_of(text, width, CharProps { fonts: fonts(font, "SimSun"), size: Some(24), ..Default::default() }, default, change)
}

fn line_of(text: &str, width: f32, props: CharProps, default: &str, change: impl Fn(&mut Settings)) -> String {
    let mut doc = Document::default();
    let settings = Arc::make_mut(&mut doc.settings);
    (settings.compat_mode, settings.compress_punctuation) = (14, true);
    change(settings);
    Arc::make_mut(&mut doc.styles).default_chars.fonts = fonts("Times New Roman", default);
    let s = Arc::make_mut(&mut doc.final_section);
    let room = s.page_w - s.margin_left - s.margin_right;
    let mut p = Paragraph::new(text, Arc::new(props));
    p.props = ParaProps { indent_right: Some(room - (width * 20.0) as i32), ..Default::default() }.into();
    doc.body = vec![Block::para(p)].into();
    let layout = Engine::new().layout(&doc);
    let Some(Item::Para(p)) = layout.pages[0].items.iter().find(|i| matches!(i, Item::Para(_))) else { unreachable!() };
    let end = p.layout.lines[0].clusters.end as usize;
    let shaped = &p.layout.shaped;
    shaped.text[..shaped.clusters[end - 1].end as usize].trim_end().to_string()
}

#[test]
fn lines_that_can_be_squeezed_keep_hyphenated_words() {
    let line = |compress| first_line("sealed, temperature-uniform design", 135.0, "SimSun", "SimSun", |s| s.compress_punctuation = compress);
    assert_eq!(line(true), "sealed,");
    assert_eq!(line(false), "sealed, temperature-");
}

#[test]
fn a_western_mark_hangs_past_the_edge_in_chinese_text() {
    let line = |lang: &str, over: f32, mode| {
        let props = CharProps { fonts: fonts("SimSun", "SimSun"), size: Some(24), east_asian_lang: Some(lang.into()), ..Default::default() };
        line_of("nnnnnnnn nnnnnnnnnn, mmmmmmmm", 120.0 - over, props, "SimSun", |s| (s.compat_mode, s.compress_punctuation) = (mode, false))
    };
    assert_eq!(line("zh-CN", 5.5, 14), "nnnnnnnn nnnnnnnnnn,");
    assert_eq!(line("ja-JP", 5.5, 14), "nnnnnnnn nnnnnnnnnn,");
    assert_eq!(line("zh-CN", 6.5, 14), "nnnnnnnn");
    assert_eq!(line("en-US", 5.5, 14), "nnnnnnnn");
    assert_eq!(line("zh-CN", 5.5, 15), "nnnnnnnn");
}
