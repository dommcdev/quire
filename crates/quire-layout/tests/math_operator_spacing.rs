//! Word spaces an equation's symbols by what's either side of them: relations 5/18 em, binary
//! operators 4/18 em, punctuation 1/6 em after it. A sign with nothing to its left to work on
//! has no space. Structures such as fractions are kept 1/6 em from letters, but not from the ends.
//! Measured in Word at 20 pt.

use std::sync::Arc;

use quire_layout::math::Piece;
use quire_layout::*;
use quire_model::*;

const EM: f32 = 20.0;

/// Where each glyph of an equation within text starts, in ems, and the equation's width.
fn glyphs(xml: &str) -> (Vec<(String, f32)>, f32) {
    let props = Arc::new(CharProps { fonts: Fonts::all("Arial"), size: Some(40), ..Default::default() });
    let mut p = Paragraph::new("q z", props.clone());
    p.insert_object(2, Inline::Opaque(format!("<m:oMath>{xml}</m:oMath>").into()), &props);
    let mut doc = Document::default();
    doc.body = vec![Block::para(p)];
    let l = Engine::new().layout(&doc);
    let Some(Item::Para(pp)) = l.pages[0].items.iter().find(|i| matches!(i, Item::Para(_))) else { panic!("no text") };
    let ObjBox::Math { parts, w, .. } = &pp.layout.shaped.objects[0] else { panic!("no equation") };
    let mut found: Vec<_> = parts.iter().filter_map(|(x, _, p)| match p {
        Piece::Text(t, _) if !t.trim().is_empty() => Some((t.to_string(), x / EM)),
        _ => None,
    }).collect();
    found.sort_by(|a, b| a.1.total_cmp(&b.1));
    (found, w / EM)
}

fn run(t: &str) -> String {
    format!("<m:r><m:t>{t}</m:t></m:r>")
}

/// Where the glyphs of the run `t` start.
fn starts(t: &str) -> Vec<f32> {
    glyphs(&run(t)).0.into_iter().map(|g| g.1).collect()
}

fn near(got: &[f32], word: &[f32]) {
    assert!(got.len() == word.len() && got.iter().zip(word).all(|(a, b)| (a - b).abs() < 0.012), "{got:?}, in Word {word:?}");
}

#[test]
fn symbols_are_spaced_by_their_neighbours() {
    near(&starts("a=a"), &[0.0, 0.858, 1.884]);
    near(&starts("x=x"), &[0.0, 0.840, 1.866]);
    // A sign is unary at the start and after a relation.
    let (unary, binary) = (starts("−a")[1], starts("1−a"));
    assert!((binary[2] - binary[1] - unary - 4.0 / 18.0).abs() < 0.01, "{binary:?} {unary}");
    let after = starts("a=−a");
    assert!((after[3] - after[2] - unary).abs() < 0.01, "{after:?}");
    // After a comma, but not in a number.
    assert!((starts("1,a")[2] - starts("1,1")[2] - 1.0 / 6.0).abs() < 0.01);
}

#[test]
fn structures_are_kept_apart_from_letters_only() {
    let f = format!("<m:f><m:num>{0}</m:num><m:den>{0}</m:den></m:f>", run("1"));
    let alone = glyphs(&f).1;
    let two = glyphs(&run("1")).1;
    let between = glyphs(&format!("{0}{f}{0}", run("1"))).1;
    assert!((between - alone - two * 2.0 - 2.0 / 6.0).abs() < 0.01, "{between} {alone} {two}");
}
