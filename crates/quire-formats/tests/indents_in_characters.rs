//! `w:ind` in hundredths of a character.
use quire_model::*;

#[test]
fn indents_in_characters_are_kept() {
    let mut d = Document::default();
    let mut p = Paragraph::new("a", Default::default());
    let c = IndentChars { left: Some(0), right: Some(150), first: Some(-200) };
    p.props = ParaProps { indent_left: Some(300), indent_chars: c, ..Default::default() };
    d.body = vec![Block::para(p)];
    let d = quire_formats::docx::read(&quire_formats::docx::write(&d).unwrap()).unwrap();
    let p = &d.body[0].as_para().unwrap().props;
    assert_eq!((p.indent_chars, p.indent_left, p.indent_first), (c, Some(300), None));
}
