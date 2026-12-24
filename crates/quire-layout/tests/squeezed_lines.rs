use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

fn fonts(ascii: &str, east_asia: &str) -> Fonts {
    let name = |n: &str| Some(FontRef::Name(n.into()));
    Fonts { ascii: name(ascii), h_ansi: name(ascii), east_asia: name(east_asia), ..Default::default() }
}

/// The first line of 12pt `text` in lines `width` points wide.
fn first_line(text: &str, width: f32, font: &str, default: &str, change: impl Fn(&mut Settings)) -> String {
    let mut doc = Document::default();
    let settings = Arc::make_mut(&mut doc.settings);
    (settings.compat_mode, settings.compress_punctuation) = (14, true);
    change(settings);
    Arc::make_mut(&mut doc.styles).default_chars.fonts = fonts("Times New Roman", default);
    let s = Arc::make_mut(&mut doc.final_section);
    let room = s.page_w - s.margin_left - s.margin_right;
    let mut p = Paragraph::new(text, Arc::new(CharProps { fonts: fonts(font, "SimSun"), size: Some(24), ..Default::default() }));
    p.props = ParaProps { indent_right: Some(room - (width * 20.0) as i32), ..Default::default() }.into();
    doc.body = vec![Block::para(p)].into();
    let layout = Engine::new().layout(&doc);
    let Some(Item::Para(p)) = layout.pages[0].items.iter().find(|i| matches!(i, Item::Para(_))) else { unreachable!() };
    let end = p.layout.lines[0].clusters.end as usize;
    let shaped = &p.layout.shaped;
    shaped.text[..shaped.clusters[end - 1].end as usize].trim_end().to_string()
}

const WORDS: &str = "mnop hijk uvwx mnop hijk uvwx mnop hijk";
/// Six of them, 6pt a letter.
const SIX: &str = "mnop hijk uvwx mnop hijk uvwx";

#[test]
fn spaces_give_way_to_another_word_before_word_2013() {
    let line = |over: f32, change: fn(&mut Settings)| first_line(WORDS, 174.0 - over, "SimSun", "SimSun", change);
    assert_eq!(line(14.0, |_| {}), SIX);
    assert_eq!(line(16.0, |_| {}), "mnop hijk uvwx mnop hijk");
    assert_eq!(line(2.0, |s| s.compat_mode = 15), "mnop hijk uvwx mnop hijk");
    assert_eq!(line(2.0, |s| s.compress_punctuation = false), "mnop hijk uvwx mnop hijk");
}

#[test]
fn only_where_the_default_east_asian_font_is_one() {
    assert_eq!(first_line(WORDS, 172.0, "SimSun", "Times New Roman", |_| {}), "mnop hijk uvwx mnop hijk");
}

#[test]
fn balanced_spaces_keep_a_quarter_of_the_size() {
    let line = |balance| first_line(WORDS, 158.5, "Times New Roman", "SimSun", |s| s.balance_double_byte = balance);
    assert_eq!(line(false), SIX);
    assert_eq!(line(true), "mnop hijk uvwx mnop hijk");
}

#[test]
fn lines_that_can_be_squeezed_keep_hyphenated_words() {
    let line = |compress| first_line("sealed, temperature-uniform design", 135.0, "SimSun", "SimSun", |s| s.compress_punctuation = compress);
    assert_eq!(line(true), "sealed,");
    assert_eq!(line(false), "sealed, temperature-");
}

#[test]
fn latin_letters_of_chinese_fonts_are_half_as_wide() {
    for font in ["SimHei", "KaiTi", "FangSong"] {
        assert_eq!(first_line(WORDS, 174.5, font, "SimSun", |s| s.compress_punctuation = false), SIX, "{font}");
        assert_eq!(first_line(WORDS, 173.5, font, "SimSun", |s| s.compress_punctuation = false), "mnop hijk uvwx mnop hijk", "{font}");
    }
}
