//! The line of a legacy form checkbox is as tall as text of the box's size in its font, whatever the
//! drawn box's own height. Measured in Word.
use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

/// The height of a line with a checkbox, and `text` after it at 11 points.
fn height(font: &str, half_points: u16, fixed: &str, text: &str) -> f32 {
    let run = |size| Arc::new(CharProps { fonts: Fonts::all(font), size: Some(size), ..Default::default() });
    let mut p = Paragraph::new("\u{FFFC}", run(half_points));
    p.text.push_str(text);
    if !text.is_empty() {
        p.runs.push(Run { end: p.text.len() as _, props: run(22) });
    }
    p.mark = run(if fixed.is_empty() { 10 } else { half_points });
    let form = (!fixed.is_empty()).then(|| format!(r#"<w:ffData><w:checkBox>{fixed}<w:default w:val="0"/></w:checkBox></w:ffData>"#));
    p.objects.push(Inline::Field(Field { kind: FieldKind::Other, instr: "FORMCHECKBOX".into(), result: "".into(), form: form.map(Into::into) }));
    p.props = ParaProps { line: Some(LineSpacing::Multiple(1.0)), space_after: Some(0), ..Default::default() };
    let l = Engine::new().layout(&Document { body: vec![Block::para(p)], ..Default::default() });
    let Item::Para(p) = &l.pages[0].items[0] else { panic!() };
    p.layout.lines[0].height
}

#[test]
fn a_checkbox_is_as_tall_as_its_font() {
    let auto = "<w:sizeAuto/>";
    for (font, size, fixed, text, want) in [
        ("Calibri", 14, auto, "", 8.53),
        ("Calibri", 24, auto, "", 14.65),
        ("Calibri", 40, auto, "", 24.41),
        ("Arial", 20, auto, "", 11.5),
        ("Times New Roman", 28, auto, "", 16.1),
        ("Cambria", 22, auto, "", 12.89),
        ("Calibri", 24, auto, "xx", 14.65),
        ("Calibri", 14, auto, "xx", 13.42),
        ("Calibri", 22, r#"<w:size w:val="40"/>"#, "xx", 24.41),
        ("Calibri", 22, r#"<w:size w:val="10"/>"#, "xx", 13.42),
        // Without its form's data it isn't there: the line is the 5 point mark's.
        ("Arial", 20, "", "", 5.75),
    ] {
        let got = height(font, size, fixed, text);
        assert!((got - want).abs() < 0.06, "{font} {size} {fixed} {text:?}: {got} for {want}");
    }
}
