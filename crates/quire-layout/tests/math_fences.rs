//! Tall fences, matrix columns and neighbouring equations, as measured in Word at 20pt.

use std::sync::Arc;

use quire_layout::math::Piece;
use quire_layout::*;
use quire_model::*;

type Parts = Vec<(f32, f32, Piece)>;

/// The parts and widths of equations right after another, displayed.
fn equations(maths: &[&str]) -> Vec<(Parts, f32)> {
    let chars = Arc::new(CharProps { size: Some(40), ..Default::default() });
    let mut p = Paragraph::new("", chars.clone());
    for (i, math) in maths.iter().enumerate() {
        p.insert_object(i * OBJ.len_utf8(), Inline::Opaque(format!("<m:oMath>{math}</m:oMath>").into()), &chars);
    }
    let l = Engine::new().layout(&Document { body: vec![Block::para(p)], ..Default::default() });
    let Item::Para(p) = &l.pages[0].items[0] else { panic!() };
    let objects = p.layout.shaped.objects.iter();
    objects.filter_map(|o| if let ObjBox::Math { parts, w, .. } = o { Some((parts.to_vec(), *w)) } else { None }).collect()
}

fn run(text: &str) -> String {
    format!("<m:r><w:rPr><w:sz w:val=\"40\"/></w:rPr><m:t>{text}</m:t></m:r>")
}

#[test]
fn tall_fences_are_filled_outlines_in_words_sizes() {
    let rows = format!("<m:mr><m:e>{0}</m:e></m:mr>", run("a")).repeat(2);
    let (p, _) = equations(&[&format!(
        "<m:d><m:dPr><m:begChr m:val=\"[\"/><m:endChr m:val=\"⟩\"/></m:dPr><m:e><m:m>{rows}</m:m></m:e></m:d>"
    )])
    .remove(0);
    let heights: Vec<f32> = p
        .iter()
        .filter_map(|(_, _, p)| if let Piece::Fill(points) = p { Some(points) } else { None })
        .map(|points| {
            let ys = || points.iter().map(|p| p[1]);
            ys().fold(f32::MIN, f32::max) - ys().fold(f32::MAX, f32::min)
        })
        .collect();
    assert_eq!(heights.len(), 2);
    assert!((heights[0] - 32.88).abs() < 0.3 && (heights[1] - 38.7).abs() < 0.3, "{heights:?}");
}

#[test]
fn matrix_columns_are_an_em_apart() {
    let row = |n: usize| format!("<m:m><m:mr>{}</m:mr></m:m>", format!("<m:e>{}</m:e>", run("1")).repeat(n));
    let width = |n| equations(&[&row(n)])[0].1;
    let letter = equations(&[&run("11")])[0].1 - equations(&[&run("1")])[0].1;
    let gap = width(3) - width(2) - letter;
    assert!((gap - 20.0).abs() < 0.1, "{gap}");
}

#[test]
fn neighbouring_equations_are_spaced_as_one() {
    let half = format!("<m:f><m:num>{}</m:num><m:den>{}</m:den></m:f>", run("b"), run("c"));
    let fenced = format!("<m:d><m:e>{half}</m:e></m:d>");
    for middle in [fenced, run("=")] {
        let (a, z) = (run("a"), run("z"));
        let joined = equations(&[&format!("{a}{middle}{z}")])[0].1;
        let split: f32 = equations(&[&a, &middle, &z]).iter().map(|e| e.1).sum();
        assert!((joined - split).abs() < 0.1, "{middle}: {joined} {split}");
    }
}
