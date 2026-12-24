//! Scripts in equations: whole half points of size, the maths font's own letters for them, how far
//! they are tucked in at their base and apart from each other; the sizes fences come in; and rows of
//! an equation array, which are centred (all measured in Word).
use quire_layout::{Engine, Item, ObjBox, math::Piece};
use quire_model::*;
use std::sync::Arc;

/// The texts of an equation in 12 pt text with their places from the first and their sizes.
fn texts(omml: &str) -> Vec<(String, f32, f32, f32)> {
    let props = Arc::new(CharProps { size: Some(24), ..Default::default() });
    let mut p = Paragraph::new("", props.clone());
    p.insert_object(0, Inline::Opaque(format!("<m:oMath>{omml}</m:oMath>").into()), &props);
    let d = Document { body: vec![Block::para(p)], ..Default::default() };
    let l = Engine::new().layout(&d);
    let Some(pp) = l.pages[0].items.iter().find_map(|i| if let Item::Para(p) = i { Some(p) } else { None }) else { panic!() };
    let parts = pp.layout.shaped.objects.iter().find_map(|o| if let ObjBox::Math { parts, .. } = o { Some(parts.to_vec()) } else { None }).unwrap();
    let mut out: Vec<_> = parts.iter().filter_map(|(x, y, p)| if let Piece::Text(t, s) = p { Some((t.to_string(), *x, *y, s.size)) } else { None }).collect();
    let (x, y) = (out[0].1, out[0].2);
    out.iter_mut().for_each(|t| (t.1, t.2) = (t.1 - x, t.2 - y));
    out
}

fn props(size: u32) -> String {
    format!(r#"<w:rPr><w:sz w:val="{size}"/></w:rPr>"#)
}

fn run(t: &str, size: u32) -> String {
    format!("<m:r>{}<m:t>{t}</m:t></m:r>", props(size))
}

fn script(kind: &str, ctrl: u32, slots: &[(&str, &str)]) -> String {
    let slots: String = slots.iter().map(|(n, x)| format!("<m:{n}>{x}</m:{n}>")).collect();
    format!("<m:{kind}><m:{kind}Pr><m:ctrlPr>{}</m:ctrlPr></m:{kind}Pr>{slots}</m:{kind}>", props(ctrl))
}

fn check(omml: &str, word: &[(&str, f32, f32, f32)]) {
    let got = texts(omml);
    let near = |a: f32, b: f32| (a - b).abs() < 0.3;
    assert!(got.len() == word.len() && got.iter().zip(word).all(|(g, w)| g.0 == w.0 && near(g.1, w.1) && near(g.2, w.2) && near(g.3, w.3)), "{got:?} for {word:?}");
}

#[test]
fn scripts_use_the_fonts_own_letters_and_kerns() {
    let map = |ctrl, size| script("sSub", ctrl, &[("e", &run("C", 28)), ("sub", &run("map", size))]) + &run(",", 28);
    check(&map(28, 28), &[("𝐶", 0.0, 0.0, 14.0), ("𝑚", 7.5, 2.9, 10.0), ("𝑎", 16.9, 2.9, 10.0), ("𝑝", 23.1, 2.9, 10.0), (",", 30.1, 0.0, 14.0)]);
    // Not when they aren't of the construct's size.
    check(&map(22, 28), &[("𝐶", 0.0, 0.0, 14.0), ("𝑚", 8.4, 2.2, 10.0), ("𝑎", 16.8, 2.2, 10.0), ("𝑝", 22.3, 2.2, 10.0), (",", 28.3, 0.0, 14.0)]);
    let inner = script("sSub", 28, &[("e", &run("1", 28)), ("sub", &run("m", 28))]);
    let nested = script("sSub", 28, &[("e", &run("C", 28)), ("sub", &inner)]);
    assert_eq!(texts(&nested).iter().map(|t| t.3).collect::<Vec<_>>(), [14.0, 10.0, 8.0]);
}

#[test]
fn both_scripts_move_for_the_gap_between_them() {
    let both = |ctrl| texts(&script("sSubSup", ctrl, &[("e", &run("x", 28)), ("sub", &run("1", 28)), ("sup", &run("2", 28))]));
    for (ctrl, up, down) in [(28, -5.3, 3.0), (22, -4.9, 3.4)] {
        let got = both(ctrl);
        let y = |t: &str| got.iter().find(|g| g.0 == t).unwrap().2;
        assert!((y("2") - up).abs() < 0.3 && (y("1") - down).abs() < 0.3, "{got:?}");
    }
}

#[test]
fn rows_of_an_equation_array_are_centred() {
    let rows = format!("<m:eqArr><m:e>{}</m:e><m:e>{}</m:e></m:eqArr>", run("x", 48), run("xyz", 48));
    let xs: Vec<f32> = texts(&rows).iter().map(|t| t.1).collect();
    assert!((xs[0] - xs[1] - 12.3).abs() < 0.3, "{xs:?}");
}

#[test]
fn fences_come_in_the_fonts_sizes() {
    // How far what's in them is from what's before (which tall ones are kept apart from).
    let after = |inner: &str| {
        let d = format!("<m:d><m:dPr><m:ctrlPr>{}</m:ctrlPr></m:dPr><m:e>{inner}</m:e></m:d>", props(48));
        let got = texts(&(run("1", 48) + &d));
        (got.iter().filter(|t| t.0 != "1" && t.0 != "(" && t.0 != ")").map(|t| t.1).fold(f32::MAX, f32::min) - 24.0 * 0.5537) / 24.0
    };
    let x = run("x", 48);
    let sub = script("sSub", 48, &[("e", &x), ("sub", &run("p", 48))]);
    let rows = format!("<m:eqArr><m:eqArrPr><m:ctrlPr>{}</m:ctrlPr></m:eqArrPr>{}</m:eqArr>", props(48), format!("<m:e>{x}</m:e>").repeat(3));
    for (inner, word) in [(&x, 0.415), (&sub, 0.449), (&rows, 0.574 + 1.0 / 6.0)] {
        assert!((after(inner) - word).abs() < 0.012, "{} for {word}", after(inner));
    }
}
