//! The height of a line holding only an equation: a line of its text, or the ink of its parts with
//! a little room above and none below, but at least a line of the paragraph's size. Measured in
//! Word in 20pt and in 11pt paragraphs with 20pt runs.
use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

fn height(size: u16, run: Option<u16>, math: &dyn Fn(&dyn Fn(&str) -> String) -> String) -> f32 {
    let rpr = run.map(|s| format!("<w:rPr><w:sz w:val=\"{}\"/></w:rPr>", s * 2)).unwrap_or_default();
    let r = |t: &str| format!("<m:r>{rpr}<m:t>{t}</m:t></m:r>");
    let chars = Arc::new(CharProps { size: Some(size * 2), ..Default::default() });
    let mut p = Paragraph::new("", chars.clone());
    p.insert_object(0, Inline::Opaque(format!("<m:oMath>{}</m:oMath>", math(&r)).into()), &chars);
    p.props.space_after = Some(0);
    p.props.line = Some(LineSpacing::Multiple(1.0));
    let mut d = Document { body: vec![Block::para(p)], ..Default::default() };
    let mut styles = (*d.styles).clone();
    styles.default_chars.size = Some(size * 2);
    d.styles = Arc::new(styles);
    let l = Engine::new().layout(&d);
    l.pages[0].items.iter().find_map(|i| if let Item::Para(pp) = i { Some(pp.layout.height) } else { None }).expect("the equation")
}

fn array(rows: &[String]) -> String {
    format!("<m:eqArr>{}</m:eqArr>", rows.iter().map(|r| format!("<m:e>{r}</m:e>")).collect::<String>())
}

fn near(got: f32, word: f32, what: &str) {
    assert!((got - word).abs() < 0.35, "{what}: {got}, in Word {word}");
}

#[test]
fn at_the_paragraphs_size() {
    near(height(20, None, &|r| r("x")), 23.44, "a letter");
    near(height(20, None, &|r| array(&[r("a")])), 23.47, "one row");
    near(height(20, None, &|r| array(&[r("a"), r("b")])), 36.04, "two rows");
    near(height(20, None, &|r| array(&[r("a"), r("b"), r("a")])), 59.44, "three rows");
    near(height(20, None, &|r| format!("<m:f><m:num>{}</m:num><m:den>{}</m:den></m:f>", r("a"), r("b"))), 41.08, "a fraction");
}

#[test]
fn larger_runs_count_for_their_ink() {
    // On their own they have a whole line, in a construct only what's drawn.
    near(height(11, Some(20), &|r| r("x")), 23.44, "a letter");
    near(height(11, Some(20), &|r| array(&[r("a")])), 12.88, "one row");
    near(height(11, Some(20), &|r| array(&[r("a"), r("b")])), 28.96, "two rows");
    near(height(11, Some(20), &|r| format!("<m:sSub><m:e>{}</m:e><m:sub>{}</m:sub></m:sSub>", r("x"), r("1"))), 16.72, "a subscript");
    near(height(11, Some(20), &|r| format!("<m:sSup><m:e>{}</m:e><m:sup>{}</m:sup></m:sSup>", r("x"), r("2"))), 20.92, "a superscript");
}
