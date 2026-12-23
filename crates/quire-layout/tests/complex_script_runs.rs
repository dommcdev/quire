//! Right-to-left runs and complex script ones (`w:cs`) have that script's font, size, weight and
//! slant, whatever their letters; in others its letters are as any text (measured in Word).

use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

fn props() -> CharProps {
    let name = |n: &str| Some(FontRef::Name(n.into()));
    CharProps {
        fonts: Fonts { ascii: name("Caladea"), h_ansi: name("Caladea"), cs: name("Carlito"), east_asia: None },
        size: Some(40),
        cs_size: Some(20),
        bold: Some(false),
        cs_bold: Some(true),
        italic: Some(false),
        cs_italic: Some(true),
        ..Default::default()
    }
}

fn lay(text: &str, props: CharProps, bidi: bool) -> Arc<ParaLayout> {
    let mut d = Document::default();
    let mut p = Paragraph::new(text, Arc::new(props));
    p.props.bidi = Some(bidi);
    d.body = vec![Block::para(p)];
    let l = Engine::new().layout(&d);
    l.pages[0].items.iter().find_map(|i| if let Item::Para(p) = i { Some(p.layout.clone()) } else { None }).unwrap()
}

/// The font, size, weight and slant of each letter's text.
fn styles(text: &str, props: CharProps) -> Vec<(&'static str, f32, bool, bool)> {
    let l = lay(text, props, false);
    l.shaped.clusters.iter().map(|c| &l.shaped.styles[c.style as usize]).map(|s| (s.family, s.size, s.bold, s.italic)).collect()
}

#[test]
fn marked_runs_are_in_the_complex_script_font() {
    let (rtl, complex) = (CharProps { rtl: Some(true), ..props() }, CharProps { complex: Some(true), ..props() });
    let own = ("Caladea", 20.0, false, false);
    let cs = ("Carlito", 10.0, true, true);
    let upright = ("Carlito", 10.0, true, false);
    assert_eq!(styles("a1", props()), [own, own]);
    assert_eq!(styles("a1", complex.clone()), [cs, cs]);
    assert_eq!(styles("a", rtl.clone()), [upright]);
    assert_eq!(styles("1", rtl.clone()), [("Caladea", 10.0, true, false)]);
    // Right-to-left text slants in Hebrew alone.
    assert_eq!(styles("a", CharProps { cs_lang: Some("he-IL".into()), ..rtl.clone() }), [cs]);
    assert_eq!(styles("a", CharProps { cs_lang: Some("ar-SA".into()), ..rtl }), [upright]);
}

#[test]
fn an_unmarked_letter_has_the_size_of_other_text() {
    let l = lay("ש", props(), false);
    assert_eq!(l.shaped.styles[l.shaped.clusters[0].style as usize].size, 20.0);
}

#[test]
fn empty_right_to_left_paragraphs_have_the_complex_size() {
    let height = |p: CharProps, bidi| lay("", p, bidi).lines[0].height;
    let tall = CharProps { cs_size: Some(80), ..props() };
    assert!((height(tall.clone(), true) - 2.0 * height(tall, false)).abs() < 0.1);
}
