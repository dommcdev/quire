//! With `w:balanceSingleByteDoubleByteWidth`, spaces next to each other or beside an East Asian letter
//! are as wide as half of one, or as their font's average letter where the run's East Asian font is a
//! Western one; but only in documents whose defaults have an East Asian font. Measured in Word.
use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

/// How wide the line is, in ems.
fn width(text: &str, font: &str, east: &str, default: &str, balance: bool) -> f32 {
    let name = |n: &str| Some(FontRef::Name(n.into()));
    let run = CharProps { fonts: Fonts { ascii: name(font), h_ansi: name(font), east_asia: name(east), ..Default::default() }, size: Some(36), ..Default::default() };
    let mut d = Document { body: vec![Block::para(Paragraph::new(text, Arc::new(run)))], ..Default::default() };
    let defaults = CharProps { fonts: Fonts { ascii: name("Times New Roman"), h_ansi: name("Times New Roman"), east_asia: name(default), ..Default::default() }, ..Default::default() };
    d.styles = Arc::new(StyleSheet::new(defaults, ParaProps::default(), Vec::new()));
    Arc::make_mut(&mut d.settings).balance_double_byte = balance;
    let l = Engine::new().layout(&d);
    let Item::Para(p) = &l.pages[0].items[0] else { panic!() };
    (p.layout.lines[0].right - p.layout.lines[0].left) / 18.0
}

#[test]
fn spaces_are_widened_where_the_document_is_east_asian() {
    let more = |text: &str, font: &str, east: &str, default: &str| width(text, font, east, default, true) - width(text, font, east, default, false);
    let check = |text: &str, font: &str, east: &str, default: &str, want: f32| {
        let got = more(text, font, east, default);
        assert!((got - want).abs() < 0.01, "{text:?} {font}/{east}, {default}: {got} for {want}");
    };
    let (times, arial, sun) = ("Times New Roman", "Arial", "SimSun");
    check("x  x", times, sun, sun, 0.5);
    check("x x x", times, sun, sun, 0.0);
    check("中 中", times, sun, sun, 0.25);
    check("x      x", arial, sun, sun, 6.0 * 0.222);
    check("x      x", arial, arial, sun, 6.0 * 0.163);
    check("x      x", times, times, sun, 6.0 * 0.151);
    check("x      x", times, arial, sun, 6.0 * 0.25);
    check("中 中", times, times, sun, 0.0);
    // The run's fonts don't tell.
    check("x      x", times, sun, times, 0.0);
    check("中 中", times, sun, arial, 0.0);
}

#[test]
fn a_space_that_opens_a_line_or_is_beside_a_tab_is_widened() {
    let more = |text: &str| width(text, "Times New Roman", "SimSun", "SimSun", true) - width(text, "Times New Roman", "SimSun", "SimSun", false);
    let near = |got: f32, want: f32| assert!((got - want).abs() < 0.01, "{got} for {want}");
    near(more(" x"), 0.25);
    near(more("x\t x"), 0.25);
    // A no-break space is only by what's after it.
    near(more("\u{a0}x"), 0.0);
    near(more("中\u{a0}x"), 0.0);
    near(more("x\u{a0}中"), 0.25);
    near(more("x\u{a0}\u{a0}x"), 0.5);
}
