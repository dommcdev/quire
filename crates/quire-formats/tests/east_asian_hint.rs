use quire_formats::docx;
use quire_model::*;
use std::sync::Arc;

#[test]
fn the_east_asian_hint_and_language_are_kept() {
    let mut doc = Document::default();
    let hinted = CharProps { font_hint: Some(FontHint::EastAsia), east_asian_lang: Some("zh-CN".into()), ..Default::default() };
    doc.body = vec![Block::para(Paragraph::new("178\u{b0}", Arc::new(hinted)))].into();
    let saved = docx::read(&docx::write(&doc).unwrap()).unwrap();
    let Block::Para(p) = &saved.body[0] else { unreachable!() };
    assert_eq!(p.props_at(0).font_hint, Some(quire_model::FontHint::EastAsia));
    assert_eq!(p.props_at(0).east_asian_lang.as_deref(), Some("zh-CN"));
}
