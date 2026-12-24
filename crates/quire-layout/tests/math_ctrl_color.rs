//! The signs and lines of an equation's constructs have the colour of their `m:ctrlPr`, a border
//! box has no room where a side is hidden, and the signs between a delimiter's arguments are as far
//! from them as in a row (measured in Word).
use quire_layout::{Engine, Item, ObjBox, math::Piece};
use quire_model::*;
use std::sync::Arc;

const RED: Rgb = Rgb(0xFF0000);
const CTRL: &str = r#"<m:ctrlPr><w:rPr><w:color w:val="FF0000"/></w:rPr></m:ctrlPr>"#;

/// The parts of an equation in 12 pt text.
fn parts(omml: &str) -> Vec<(f32, f32, Piece)> {
    let xml = format!(r#"<m:oMathPara><m:oMath>{omml}</m:oMath></m:oMathPara>"#);
    let props = Arc::new(CharProps { size: Some(24), ..Default::default() });
    let mut p = Paragraph::new("", props.clone());
    p.insert_object(0, Inline::Opaque(xml.into()), &props);
    let d = Document { body: vec![Block::para(p)], ..Default::default() };
    let l = Engine::new().layout(&d);
    let Some(pp) = l.pages[0].items.iter().find_map(|i| if let Item::Para(p) = i { Some(p) } else { None }) else { panic!() };
    pp.layout.shaped.objects.iter().find_map(|o| if let ObjBox::Math { parts, .. } = o { Some(parts.to_vec()) } else { None }).unwrap()
}

fn run(t: &str) -> String {
    format!("<m:r><m:t>{t}</m:t></m:r>")
}

/// Every text with its colour, and the rules' ones under "-".
fn colors(omml: &str) -> Vec<(String, Rgb)> {
    let parts = parts(omml);
    let mut ink = parts.iter().find_map(|(_, _, p)| if let Piece::Text(_, s) = p { Some(s.color) } else { None }).unwrap();
    let mut out = Vec::new();
    for (_, _, p) in &parts {
        match p {
            Piece::Text(t, s) => out.push((t.to_string(), s.color)),
            Piece::Ink(c) => ink = *c,
            Piece::Rule(..) | Piece::Line(..) | Piece::Fill(_) => out.push(("-".into(), ink)),
        }
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

#[test]
fn signs_and_lines_have_their_own_colour() {
    let (a, b) = (run("a"), run("b"));
    let inner = format!("<m:f><m:num>{a}</m:num><m:den>{b}</m:den></m:f>");
    let frac = format!("<m:f><m:fPr>{CTRL}</m:fPr><m:num>{a}</m:num><m:den>{b}</m:den></m:f>");
    assert_eq!(colors(&frac), [("-".into(), RED), ("𝑎".into(), Rgb::BLACK), ("𝑏".into(), Rgb::BLACK)]);
    let root = format!(r#"<m:rad><m:radPr><m:degHide m:val="1"/>{CTRL}</m:radPr><m:deg/><m:e>{inner}</m:e></m:rad>"#);
    let got = colors(&root);
    assert!(got.contains(&("√".into(), RED)), "{got:?}");
    // Its line is red, that of the fraction in it is not.
    let mut lines: Vec<Rgb> = got.iter().filter(|c| c.0 == "-").map(|c| c.1).collect();
    lines.sort_by_key(|c| c.0);
    assert_eq!(lines, [Rgb::BLACK, RED]);
}

#[test]
fn a_border_box_has_no_room_on_hidden_sides() {
    let upright = |hide: &str| {
        let parts = parts(&format!("<m:borderBox><m:borderBoxPr>{hide}</m:borderBoxPr><m:e>{}</m:e></m:borderBox>", run("c")));
        parts.iter().find_map(|(_, y, p)| if let Piece::Rule(w, h) = p && h > w { Some((*y, y + h)) } else { None }).unwrap()
    };
    let (full, open) = (upright(""), upright(r#"<m:hideTop m:val="1"/>"#));
    assert!((open.0 - full.0 - 2.8).abs() < 0.3, "{full:?} {open:?}");
    assert_eq!(open.1, full.1);
}

#[test]
fn a_comma_between_arguments_has_room_after_it() {
    let gap = |sep: &str| {
        let parts = parts(&format!(r#"<m:d><m:dPr><m:sepChr m:val="{sep}"/></m:dPr><m:e>{}</m:e><m:e>{}</m:e></m:d>"#, run("x"), run("x")));
        let x: Vec<f32> = parts.iter().filter(|p| matches!(&p.2, Piece::Text(t, _) if &**t == "𝑥")).map(|p| p.0).collect();
        x[1] - x[0]
    };
    let none = gap("");
    assert!((gap("|") - none - 3.75).abs() < 0.1);
    assert!((gap(",") - none - 4.5).abs() < 0.6, "{}", gap(",") - none);
}
