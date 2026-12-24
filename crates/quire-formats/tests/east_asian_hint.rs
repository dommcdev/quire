use quire_formats::docx;
use quire_model::*;
use std::sync::Arc;

#[test]
fn the_east_asian_hint_is_kept() {
    let mut doc = Document::default();
    let hinted = CharProps { east_asian_hint: Some(true), ..Default::default() };
    doc.body = vec![Block::para(Paragraph::new("178\u{b0}", Arc::new(hinted)))].into();
    let saved = docx::read(&docx::write(&doc).unwrap()).unwrap();
    let Block::Para(p) = &saved.body[0] else { unreachable!() };
    assert_eq!(p.props_at(0).east_asian_hint, Some(true));
}
