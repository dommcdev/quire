//! Accents in equations (`m:acc`), measured in Word: they are centred on their letter's accent
//! point, raised over tall letters, and stretch with what they cover.
use std::sync::Arc;

use quire_layout::math::Piece;
use quire_layout::{Engine, Item, ObjBox};
use quire_model::*;

const EM: f32 = 20.0;

fn run(t: &str) -> String {
    format!("<m:r><m:t>{t}</m:t></m:r>")
}

/// The pieces of `chr` over `e` (all of one equation), and the equation's width.
fn accent(chr: &str, e: &str) -> (Vec<(f32, f32, Piece)>, f32) {
    let xml = format!(r#"<m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><m:acc><m:accPr><m:chr m:val="{chr}"/></m:accPr><m:e>{e}</m:e></m:acc></m:oMath>"#);
    let chars = Arc::new(CharProps { size: Some(EM as u16 * 2), ..Default::default() });
    let mut p = Paragraph::new("x", chars.clone());
    p.insert_object(0, Inline::Opaque(xml.into()), &chars);
    let doc = Document { body: vec![Block::para(p)], ..Default::default() };
    let out = Engine::new().layout(&doc);
    let para = out.pages[0].items.iter().find_map(|i| if let Item::Para(p) = i { Some(p.layout.clone()) } else { None }).unwrap();
    let ObjBox::Math { parts, w, .. } = &para.shaped.objects[0] else { panic!("not laid out as math") };
    (parts.to_vec(), *w)
}

/// The accent's rule: its middle, bottom above the baseline and width, in ems.
fn rule(chr: &str, e: &str) -> [f32; 3] {
    let (parts, _) = accent(chr, e);
    let (x, y, w, h) = parts.iter().find_map(|(x, y, p)| if let Piece::Rule(w, h) = p { Some((*x, *y, *w, *h)) } else { None }).unwrap();
    [(x + w / 2.0) / EM, -(y + h) / EM, w / EM]
}

#[track_caller]
fn near(a: [f32; 3], b: [f32; 3]) {
    assert!(a.iter().zip(b).all(|(a, b)| (a - b).abs() < 0.012), "{a:?}, not {b:?}");
}

#[test]
fn accents_sit_on_their_letters_point_and_clear_tall_ones() {
    // A macron over a, f, A, W: its middle, its bottom, its width.
    near(rule("\u{304}", &run("a")), [0.33, 0.58, 0.258]);
    near(rule("\u{304}", &run("f")), [0.411, 0.805, 0.258]);
    near(rule("\u{304}", &run("A")), [0.446, 0.78, 0.258]);
    near(rule("\u{304}", &run("W")), [0.526, 0.77, 0.258]);
}

#[test]
fn overlines_stretch() {
    near(rule("\u{305}", &run("a")), [0.33, 0.584, 0.43]);
    near(rule("\u{305}", &run("W")), [0.528, 0.774, 0.567]);
    near(rule("\u{305}", &run("ab")), [0.56, 0.809, 1.12]);
}

#[test]
fn letters_lose_their_dot_and_keep_their_width() {
    let (parts, w) = accent("\u{302}", &run("i"));
    let has = |t: &str| parts.iter().any(|(_, _, p)| matches!(p, Piece::Text(s, _) if &**s == t));
    assert!(has("𝚤") && !has("𝑖") && has("\u{302}"));
    assert!((w / EM - 0.325).abs() < 0.01, "{}", w / EM);
}

#[test]
fn arrows_are_drawn_over_the_whole() {
    let (parts, w) = accent("\u{20D7}", &run("abc"));
    let shaft = parts.iter().find_map(|(x, _, p)| if let Piece::Line(l, _) = p { Some((*x, l[1][0] - l[0][0])) } else { None }).unwrap();
    assert!(shaft.0.abs() < 0.1 && (shaft.1 - w).abs() < 0.1, "{shaft:?} over {w}");
}
