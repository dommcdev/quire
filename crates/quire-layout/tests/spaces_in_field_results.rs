//! Spaces in a field's result size their line as little as those of the text do, except the en spaces
//! of a text form field, which size it as letters do. Measured in Word (modes 11, 14 and 15).
use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

/// The height of a line with a 20 point field, in a paragraph with a 6 point mark.
fn height(instr: &str, result: &str) -> f32 {
    let run = |size| Arc::new(CharProps { fonts: Fonts::all("Times New Roman"), size: Some(size), ..Default::default() });
    let mut p = Paragraph::new("\u{FFFC}", run(40));
    p.mark = run(12);
    p.objects.push(Inline::Field(Field { kind: FieldKind::Other, instr: instr.into(), result: result.into(), form: None }));
    p.props = ParaProps { line: Some(LineSpacing::Multiple(1.0)), space_after: Some(0), ..Default::default() };
    let l = Engine::new().layout(&Document { body: vec![Block::para(p)], ..Default::default() });
    let Item::Para(p) = &l.pages[0].items[0] else { panic!() };
    p.layout.lines[0].height
}

#[test]
fn only_a_text_form_fields_en_spaces_size_a_line() {
    let (small, large) = (6.9, 23.0);
    for (instr, result, want) in [
        ("FORMTEXT", "\u{2002}\u{2002}\u{2002}\u{2002}\u{2002}", large),
        ("FORMTEXT", "\u{2002}", large),
        ("FORMTEXT", "\u{2002}\u{2002} ", large),
        ("FORMTEXT", "x", large),
        ("FORMTEXT", "     ", small),
        ("FORMTEXT", "\u{2003}\u{2003}", small),
        ("FORMTEXT", "\u{2005}\u{2005}", small),
        ("QUOTE \"x\"", "\u{2002}\u{2002}", small),
        ("QUOTE \"x\"", "     ", small),
        ("QUOTE \"x\"", "x", large),
    ] {
        let got = height(instr, result);
        assert!((got - want).abs() < 0.1, "{instr} {result:?}: {got} for {want}");
    }
}
