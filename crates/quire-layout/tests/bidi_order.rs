//! The order words of both directions are seen in, against Word: each stretch of runs with (or
//! without) `w:rtl` has its spaces and punctuation go in its own direction. And how full Word
//! packs the lines of the kashida justifications.
use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

fn place(runs: &[(&str, bool)], props: ParaProps) -> ParaPlace {
    let mut d = Document::default();
    let st = Arc::make_mut(&mut d.styles);
    st.default_chars.fonts = Fonts::all("Carlito");
    st.default_chars.size = Some(22);
    let mut p = Paragraph::new("", Arc::default());
    for &(text, rtl) in runs {
        let at = p.len();
        p.insert_str(at, text, &Arc::new(CharProps { rtl: rtl.then_some(true), ..Default::default() }));
    }
    p.props = props;
    d.body = vec![Block::para(p)];
    d.styles_changed();
    let l = Engine::new().layout(&d);
    let Item::Para(pp) = &l.pages[0].items[0] else { panic!("expected a paragraph") };
    pp.clone()
}

fn lay(runs: &[(&str, bool)], props: ParaProps) -> Arc<ParaLayout> {
    place(runs, props).layout
}

/// The characters of a line from left to right (Hebrew letters as capitals: alef is A).
fn seen(l: &ParaLayout, line: usize) -> String {
    let at = |k: u32| (l.xs[k as usize], &l.shaped.clusters[k as usize]);
    let mut cs: Vec<_> = l.lines[line].clusters.clone().map(at).collect();
    cs.sort_by(|a, b| a.0.total_cmp(&b.0));
    let text: String = cs.iter().map(|(_, c)| &l.shaped.text[c.start as usize..c.end as usize]).collect();
    text.chars().map(|c| if ('א'..='ת').contains(&c) { (b'A' + (c as u32 - 'א' as u32) as u8) as char } else { c }).collect::<String>().trim().to_owned()
}

#[test]
fn stretches_go_in_their_own_direction() {
    let (a, b) = ("אבג", "דהו");
    let mix = format!("{a} abc def {b}.");
    let order = |bidi: bool, runs: &[(&str, bool)]| seen(&lay(runs, ParaProps { bidi: Some(bidi), ..Default::default() }), 0);
    for bidi in [true, false] {
        assert_eq!(order(bidi, &[(&mix, true)]), ".FED abc def CBA");
        assert_eq!(order(bidi, &[(&mix, false)]), "CBA abc def FED.");
        assert_eq!(order(bidi, &[("abc def.", true)]), ".abc def");
        assert_eq!(order(bidi, &[("abc def.", false)]), "abc def.");
        // The percent sign isn't part of the number.
        assert_eq!(order(bidi, &[("12.5% abc", true)]), "abc %12.5");
    }
    assert_eq!(order(true, &[("אבג 12 (abc) 3/4", true)]), "(abc) 3/4 12 CBA");
    assert_eq!(order(true, &[("(אבג) [abc]", true)]), "]abc[ )CBA(");
    assert_eq!(order(true, &[("(אבג) [abc]", false)]), "(CBA) [abc]");
    let three = [("אבג ", true), ("abc", false), (" def.", true)];
    assert_eq!(order(true, &three), ".def abc CBA");
    assert_eq!(order(false, &three), "CBAabc.def");
    let four = [("אבג: ", true), ("(abc)", false), (" - ", true), ("xyz", false), (".", true)];
    assert_eq!(order(true, &four), ".xyz - (abc) :CBA");
    assert_eq!(order(false, &four), ":CBA(abc) - xyz.");
}

#[test]
fn stretched_and_styled_words_keep_their_order() {
    let words = "אבג דהו זחט ".repeat(12);
    let props = |align| ParaProps { bidi: Some(true), align: Some(align), ..Default::default() };
    let p = place(&[(&words, true)], props(Align::Justify));
    let l = &p.layout;
    assert!(l.lines.len() > 1 && seen(l, 0).ends_with("IHG FED CBA"), "{}", seen(l, 0));
    // Each word is drawn on its own, from right to left.
    let first: Vec<_> = l.frags.iter().filter(|f| f.line == 0).collect();
    assert!(first.len() > 5 && first.iter().all(|f| f.rtl) && first.windows(2).all(|w| w[1].x < w[0].x));
    // The caret goes from the right to the left, and clicks find their way back.
    assert!(l.caret_x(0, 0) > l.caret_x(0, 2) && l.caret_x(0, 2) > l.caret_x(0, 8));
    for off in [0, 2, 9, 14] {
        assert_eq!(p.hit(0, p.x + l.caret_x(0, off), false), off);
    }
}

#[test]
fn kashida_lines_are_packed_less() {
    // Lines of 468pt, of which the text may take all, 90% or 80%.
    let words = "nnnnn ".repeat(60);
    let lines = |align| lay(&[(&words, false)], ParaProps { align: Some(align), ..Default::default() });
    for (align, share) in [(Align::LowKashida, 1.0), (Align::MediumKashida, 0.9), (Align::HighKashida, 0.8)] {
        let l = lines(align);
        let width = |r: std::ops::Range<usize>| l.shaped.clusters[r].iter().map(|c| c.adv).sum::<f32>();
        let end = l.lines[0].clusters.end as usize;
        // Up to the space ending the line, and with one more word.
        assert!(width(0..end - 1) <= 468.0 * share + 0.1 && width(0..end + 5) > 468.0 * share, "{align:?}");
        // It's stretched all the same.
        assert!((l.xs[end - 1] - 468.0).abs() < 0.1, "{align:?}");
    }
}
