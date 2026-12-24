//! Equations in a line of text: how far they reach above and below its baseline, and the spaces
//! around them with `w:balanceSingleByteDoubleByteWidth`. Measured in Word.
use std::sync::Arc;

use quire_layout::{Engine, Item, ParaLayout};
use quire_model::*;

fn layout(text: &str, size: u16, math: &str, balance: bool) -> Arc<ParaLayout> {
    layout_in(text, size, math, balance, Some("Times New Roman"))
}

fn layout_in(text: &str, size: u16, math: &str, balance: bool, east: Option<&str>) -> Arc<ParaLayout> {
    let mut d = Document::default();
    Arc::make_mut(&mut d.settings).balance_double_byte = balance;
    Arc::make_mut(&mut d.styles).default_chars.fonts = Fonts::default();
    let props = Arc::new(CharProps { fonts: Fonts { east_asia: east.map(|e| FontRef::Name(e.into())), ..Fonts::all("Times New Roman") }, size: Some(size), ..Default::default() });
    let (before, after) = text.split_once('|').unwrap();
    let mut p = Paragraph::new(&format!("{before}{after}"), props.clone());
    if !math.is_empty() {
        p.insert_object(before.len(), Inline::Opaque(format!("<m:oMath>{math}</m:oMath>").into()), &props);
    }
    p.props = ParaProps { line: Some(LineSpacing::Multiple(1.0)), space_before: Some(0), space_after: Some(0), ..Default::default() };
    d.body = vec![Block::para(p)];
    let l = Engine::new().layout(&d);
    let Some(Item::Para(p)) = l.pages[0].items.iter().find(|i| matches!(i, Item::Para(_))) else { unreachable!() };
    p.layout.clone()
}

fn run(text: &str) -> String {
    format!(r#"<m:r><w:rPr><w:sz w:val="144"/></w:rPr><m:t>{text}</m:t></m:r>"#)
}

fn ctrl(name: &str, more: &str) -> String {
    format!(r#"<m:{name}Pr>{more}<m:ctrlPr><w:rPr><w:sz w:val="144"/></w:rPr></m:ctrlPr></m:{name}Pr>"#)
}

fn sup(e: &str, sup: &str) -> String {
    format!("<m:sSup>{}<m:e>{e}</m:e><m:sup>{sup}</m:sup></m:sSup>", ctrl("sSup", ""))
}

fn frac(num: &str, den: &str) -> String {
    format!("<m:f>{}<m:num>{num}</m:num><m:den>{den}</m:den></m:f>", ctrl("f", ""))
}

fn root(e: &str) -> String {
    format!("<m:rad>{}<m:deg/><m:e>{e}</m:e></m:rad>", ctrl("rad", r#"<m:degHide m:val="1"/>"#))
}

#[test]
fn an_equation_has_room_above_its_ink() {
    let quarter = frac(&run("1"), &run("4"));
    for (math, asc, desc) in [
        (run("ω"), 68.4, 16.0),
        (sup(&run("5"), &run("p")), 68.4, 16.0),
        (sup(&run("5"), &run("b")), 71.8, 16.0),
        (sup(&run("5"), &quarter), 101.8, 16.0),
        (sup(&run("5"), &sup(&run("y"), &run("2"))), 82.1, 16.0),
        (sup(&run("5"), &root(&run("2"))), 85.5, 16.0),
        (root(&quarter), 119.6, 56.2),
        (quarter, 85.6, 36.3),
    ] {
        let line = &layout("x|x", 20, &math, false).lines[0];
        assert!((line.ascent - asc).abs() < 1.3 && (line.descent - desc).abs() < 1.3, "{math}: {} {}, Word {asc} {desc}", line.ascent, line.descent);
    }
}

#[test]
fn balanced_spaces_are_as_wide_as_a_letter_beside_equations() {
    let end = |text, math: &str, east, balance| layout_in(text, 40, math, balance, east).lines[0].right;
    let plus = run("+").replace("144", "40");
    let (simsun, times) = (Some("SimSun"), Some("Times New Roman"));
    for (text, math, east, wider) in [
        ("H | H", &*plus, simsun, 10.0),
        ("H  |  H", &plus, simsun, 20.0),
        ("H| H", &plus, simsun, 5.0),
        ("H H|H", &plus, simsun, 0.0),
        ("H | H", &plus, times, 6.0),
        ("H | H", &plus, None, 6.0),
        ("H 汉 H|", "", simsun, 10.0),
        ("H 가 H|", "", simsun, 10.0),
        ("H 汉 H|", "", times, 0.0),
        ("H 汉 H|", "", None, 6.0),
        ("H … H|", "", simsun, 0.0),
    ] {
        let by = end(text, math, east, true) - end(text, math, east, false);
        assert!((by - wider).abs() < 0.1, "{text} {east:?}: {by}, Word {wider}");
    }
}
