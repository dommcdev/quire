//! What Word sets text in when it doesn't have the font, and symbol fonts' own measures. Measured
//! in Word.
use quire_layout::{Engine, Item};
use quire_model::fonts::{stand_in, word_font};
use quire_model::*;
use std::sync::Arc;

fn listed(name: &str, roman: bool, charset: u8) -> ListedFont {
    ListedFont { name: name.into(), roman, charset }
}

#[test]
fn the_font_table_tells_the_stand_in() {
    let of = |name: &str, roman, charset| stand_in(name, Some(&listed(name, roman, charset)));
    assert_eq!(of("Zzq", true, 0), "Cambria");
    assert_eq!(of("Zzq", false, 0), "Calibri");
    assert_eq!(stand_in("Zzq", None), "Cambria");
    // Some names have their own, however they're listed.
    assert_eq!(of("Geneva", false, 0), "Arial");
    assert_eq!(of("New York", false, 0), "Times New Roman");
    assert_eq!(of("Futura Bk BT", true, 0), "Century Gothic");
    // East Asian character sets come before that.
    assert_eq!(of("Arial Unicode MS", false, 0x86), "Microsoft YaHei");
    assert_eq!(of("Times Zzq", true, 0x88), "PMingLiU");
    assert_eq!(of("Zzq", true, 0xB1), "Times New Roman");
    assert!(word_font("Arial Black") && word_font("montserrat") && !word_font("Geneva"));
}

fn run(font: &str, listed_fonts: Vec<ListedFont>, text: &str) -> (f32, f32) {
    let mut d = Document { listed_fonts: Arc::new(listed_fonts), ..Default::default() };
    let props = Arc::new(CharProps { fonts: Fonts::all(font), size: Some(40), ..Default::default() });
    d.body = vec![Block::para(Paragraph::new(text, props))];
    let l = Engine::new().layout(&d);
    let line = l.pages[0].items.iter().find_map(|i| if let Item::Para(p) = i { Some(p.layout.lines[0].clone()) } else { None }).unwrap();
    (line.right - line.left, line.height)
}

#[test]
fn text_takes_the_stand_ins_measures() {
    let text = "Hamburgefonstiv";
    assert_eq!(run("Zzq", vec![listed("Zzq", false, 0)], text), run("Calibri", vec![], text));
    assert_eq!(run("Zzq", vec![listed("Zzq", true, 0)], text), run("Cambria", vec![], text));
    assert_ne!(run("Calibri", vec![], text), run("Cambria", vec![], text));
}

#[test]
fn a_symbol_keeps_its_fonts_width() {
    // Symbol's "exists" is 1124/2048 em wide.
    let (w, _) = run("Symbol", vec![], "\u{2203}");
    assert!((w - 20.0 * 1124.0 / 2048.0).abs() < 0.05, "{w}");
}

#[test]
fn a_heading_stays_with_two_lines_of_the_next_paragraph() {
    let page_of_heading = |widow_control| {
        let mut d = Document::default();
        let fixed = |text: &str, height: i32| {
            let mut p = Paragraph::new(text, Arc::default());
            p.props.line = Some(LineSpacing::Exact(height));
            p.props.widow_control = Some(widow_control);
            p
        };
        let room = d.final_section.page_h - d.final_section.margin_top - d.final_section.margin_bottom;
        let mut heading = fixed("heading", 400);
        heading.props.keep_next = Some(true);
        // Room for the heading and one line more.
        d.body = vec![Block::para(fixed("filler", room - 900)), Block::para(heading), Block::para(fixed(&"word ".repeat(120), 400))];
        let l = Engine::new().layout(&d);
        l.pages.iter().position(|p| p.items.iter().any(|i| matches!(i, Item::Para(p) if p.layout.shaped.text.starts_with("heading")))).unwrap()
    };
    assert_eq!(page_of_heading(true), 1);
    assert_eq!(page_of_heading(false), 0);
}
