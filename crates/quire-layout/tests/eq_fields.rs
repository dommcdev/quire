//! `EQ` fields, measured in Word with 20 pt Arial between two letters.
use std::sync::Arc;

use quire_layout::math::Piece;
use quire_layout::*;
use quire_model::*;

fn arial(size: u16) -> Arc<CharProps> {
    Arc::new(CharProps { fonts: Fonts::all("Arial"), size: Some(size), ..Default::default() })
}

/// The width, letters with their places, how many strokes there are, and the line's height. `~`
/// has what follows it at half the size, up to the next one.
fn eq(code: &str) -> (f32, Vec<(String, f32, f32)>, usize, f32) {
    let mut p = Paragraph::default();
    for (i, part) in code.split('~').enumerate() {
        p.insert_str(p.len(), part, &arial(if i % 2 == 0 { 40 } else { 20 }));
    }
    let mut line = Paragraph::new("AB", arial(40));
    line.insert_object(1, Inline::Eq(Arc::new(EqField { code: p })), &arial(40));
    line.props.line = Some(LineSpacing::Multiple(1.0));
    let mut doc = Document::default();
    doc.body = vec![Block::para(line)];
    let l = Engine::new().layout(&doc);
    let line = l.pages[0].items.iter().find_map(|i| if let Item::Para(pp) = i { Some(pp) } else { None }).unwrap();
    let ObjBox::Math { w, parts, .. } = &line.layout.shaped.objects[0] else { panic!("no field") };
    let text = parts.iter().filter_map(|(x, y, p)| if let Piece::Text(t, _) = p { Some((t.to_string(), *x, *y)) } else { None }).collect();
    (*w, text, parts.iter().filter(|p| !matches!(p.2, Piece::Text(..))).count(), line.layout.lines[0].height)
}

#[track_caller]
fn check(code: &str, w: f32, want: &[(&str, f32, f32)]) {
    let (got_w, got, ..) = eq(code);
    assert!((got_w - w).abs() < 0.4, "{code}: {got_w} wide instead of {w}");
    let same = |a: &(String, f32, f32), b: &(&str, f32, f32)| a.0 == b.0 && (a.1 - b.1).abs() < 0.4 && (a.2 - b.2).abs() < 0.4;
    assert!(got.len() == want.len() && got.iter().zip(want).all(|(a, b)| same(a, b)), "{code}: {got:?} instead of {want:?}");
}

#[test]
fn letters_go_where_word_has_them() {
    check(r"eq \o(W,i)", 18.84, &[("W", 0.0, 0.0), ("i", 7.2, 0.0)]);
    check(r"eq \o\ar(W,i)", 18.84, &[("W", 0.0, 0.0), ("i", 14.4, 0.0)]);
    check(r"EQ \o\ad(\s\up 10(~ru~),E)", 13.32, &[("r", 0.0, -10.0), ("u", 7.76, -10.0), ("E", 0.0, 0.0)]);
    check(r#"EQ \* jc2 \* "Font:Arial" \* hps20 \o\ad(\s\up 10(~ru~),W)"#, 18.84, &[("r", 2.5, -10.0), ("u", 10.8, -10.0), ("W", 0.0, 0.0)]);
    check(r"eq \s\do8(a)c", 21.12, &[("a", 0.0, 8.0), ("c", 11.16, 0.0)]);
    check(r"eq \f(a,b)", 11.16, &[("a", 0.0, -13.44), ("b", 0.0, 9.72)]);
    check(r"eq \f(~a~,~b~)", 5.52, &[("a", 0.0, -11.16), ("b", 0.0, 0.36)]);
    check(r"eq \a\ar\co2\vs4\hs6(W,b,c,d)", 42.1, &[("W", 6.0, -15.36), ("b", 30.9, -15.36), ("c", 14.9, 11.64), ("d", 30.9, 11.64)]);
    check(r"eq \x(a)", 19.08, &[("a", 4.08, 0.0)]);
    check(r"eq \r(3,x)", 28.44, &[("3", 1.08, -13.08), ("x", 18.36, 0.0)]);
    check(r"eq \b\lc\((a)", 15.72, &[("a", 4.56, 0.0)]);
    check(r"eq \i(a,b,x)", 19.68, &[("a", 0.0, 23.88), ("b", 0.0, -22.2), ("x", 9.6, 0.0)]);
    check(r"eq \d\fo20()", 20.0, &[]);
}

#[test]
fn sparse_array_keeps_spacing_without_allocating_empty_columns() {
    assert_eq!(eq(r"eq \a\co2147483647(W,i)"), eq(r"eq \a\co2(W,i)"));
    let width = eq(r"eq \a\co2\hs3(W,i)").0;
    assert!((eq(r"eq \a\co5\hs3(W,i)").0 - width - 9.0).abs() < 0.01);
}

#[test]
fn strokes_and_heights() {
    for (code, strokes) in [(r"eq \x(a)", 4), (r"eq \x\to\bo(a)", 2), (r"eq \f(a,b)", 1), (r"eq \r(x)", 1), (r"eq \b(a)", 2), (r"eq \d\fo20\li()", 1), (r"eq \o(a,b)", 0)] {
        assert_eq!(eq(code).2, strokes, "{code}");
    }
    let plain = eq("eq a").3;
    for (code, more) in [(r"eq \o(a,b)", 0.0), (r"eq \s\up8(a)", 8.0), (r"eq \x(a)", 8.0), (r"eq \f(a,b)", 24.2)] {
        let got = eq(code).3 - plain;
        assert!((got - more).abs() < 0.5, "{code}: {got} instead of {more}");
    }
    // One that's malformed says so.
    assert_eq!(eq(r"eq \f(a)").1.iter().map(|t| t.0.as_str()).collect::<String>(), "Error!");
}
