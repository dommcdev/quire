//! Numbers in right-to-left text go by its language, and Arabic letters a font lacks are Arial's.
//! Measured in Word.
use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

fn lay(text: &str, props: CharProps) -> Arc<ParaLayout> {
    let mut d = Document::default();
    let mut p = Paragraph::new(text, Arc::new(CharProps { rtl: Some(true), size: Some(28), cs_size: Some(28), ..props }));
    p.props.bidi = Some(true);
    d.body = vec![Block::para(p)];
    let l = Engine::new().layout(&d);
    let Item::Para(pp) = &l.pages[0].items[0] else { panic!("expected a paragraph") };
    pp.layout.clone()
}

/// The characters from left to right.
fn seen(text: &str, lang: &str) -> String {
    let l = lay(text, CharProps { fonts: Fonts::all("Carlito"), cs_lang: (!lang.is_empty()).then(|| lang.into()), ..Default::default() });
    let cl = &l.shaped.clusters;
    let mut cs: Vec<_> = (0..cl.len()).map(|k| (l.xs[k], &l.shaped.text[cl[k].start as usize..cl[k].end as usize])).collect();
    cs.sort_by(|a, b| a.0.total_cmp(&b.0));
    cs.iter().map(|c| c.1).collect::<String>().trim().to_owned()
}

#[test]
fn only_hebrew_numbers_go_on_after_a_slash() {
    for lang in ["", "ar-SA", "fa-IR", "ur-PK"] {
        assert_eq!(seen("ا 51/62 ا 51:62 ا", lang), "ا 51:62 ا 62/51 ا", "{lang}");
        assert_eq!(seen("א 51/62", lang), "62/51 א", "{lang}");
    }
    assert_eq!(seen("ا 51/62 ا", "he-IL"), "ا 51/62 ا");
    assert_eq!(seen("א 51/62", "he-IL"), "51/62 א");
}

#[test]
fn numbers_before_any_letter_are_of_the_language() {
    let of = |lang| seen("51/62 51-62 %51/62", lang);
    assert_eq!(of(""), "62/51% 62-51 62/51");
    assert_eq!(of("ar-EG"), "62/51% 62-51 62/51");
    assert_eq!(of("fa-IR"), "62/%51 51-62 62/51");
    assert_eq!(of("he-IL"), "%51/62 51-62 51/62");
}

#[test]
fn arabic_letters_are_arials_and_lean() {
    if !Engine::new().shaper.fonts.is_installed("Arial") {
        return;
    }
    // Word: 28.13pt at 14pt in Cambria, which has none.
    let l = lay("درصد", CharProps { fonts: Fonts::all("Cambria"), ..Default::default() });
    let width: f32 = l.advs.iter().take(4).sum();
    assert!((width - 28.13).abs() < 0.2, "{width}");
    let l = lay("درصد", CharProps { fonts: Fonts::all("Arial"), cs_italic: Some(true), ..Default::default() });
    let st = &l.shaped.styles[l.shaped.clusters[0].style as usize];
    assert!(st.leans && !st.italic && st.family == "Arial");
}
