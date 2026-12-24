//! Word hyphenates only the languages it has proofing tools for: an English one leaves all but
//! English, French and Spanish alone (measured in Word).
use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

fn hyphenates(lang: Option<&str>, text: &str) -> bool {
    let props = CharProps { fonts: Fonts::all("Times New Roman"), size: Some(20), lang: lang.map(Into::into), ..Default::default() };
    let mut p = Paragraph::new(&[text; 12].join(" "), Arc::new(props));
    p.props.indent_right = Some(7060);
    let mut d = Document { body: vec![Block::para(p)], ..Default::default() };
    let s = Arc::make_mut(&mut d.settings);
    (s.auto_hyphenation, s.hyphenation_zone) = (true, Some(100));
    let l = Engine::new().layout(&d);
    l.pages[0].items.iter().any(|i| matches!(i, Item::Para(p) if p.layout.lines.iter().any(|l| l.hyphen)))
}

#[test]
fn only_languages_with_proofing_tools() {
    let words = "administration communication internationale";
    for lang in [None, Some("en-US"), Some("en-GB"), Some("fr-FR"), Some("es-ES")] {
        assert!(hyphenates(lang, words), "{lang:?}");
    }
    for lang in ["de-DE", "it-IT", "nl-NL", "pt-BR", "pl-PL", "ru-RU", "ja-JP"] {
        assert!(!hyphenates(Some(lang), words), "{lang}");
    }
}
