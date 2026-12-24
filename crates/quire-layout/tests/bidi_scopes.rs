//! `w:dir` and `w:bdo`, kept as the characters they stand for, and the fonts and places of
//! right-to-left runs (measured in Word).
use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

fn lay(bidi: bool, runs: &[(&str, bool)], props: &CharProps) -> Arc<ParaLayout> {
    let mut d = Document::default();
    let st = Arc::make_mut(&mut d.styles);
    st.default_chars.fonts = Fonts::all("Carlito");
    st.default_chars.size = Some(22);
    let mut p = Paragraph::new("", Arc::default());
    for &(text, rtl) in runs {
        p.insert_str(p.len(), text, &Arc::new(CharProps { rtl: rtl.then_some(true), ..props.clone() }));
    }
    p.props.bidi = Some(bidi);
    d.body = vec![Block::para(p)];
    d.styles_changed();
    let l = Engine::new().layout(&d);
    let Item::Para(pp) = &l.pages[0].items[0] else { panic!("expected a paragraph") };
    pp.layout.clone()
}

/// The characters from left to right (Hebrew letters as capitals: alef is A), without the spaces
/// around them, which may be at either end.
fn seen(bidi: bool, runs: &[(&str, bool)]) -> String {
    let l = lay(bidi, runs, &CharProps::default());
    let cl = &l.shaped.clusters;
    let mut cs: Vec<_> = (0..cl.len()).map(|k| (l.xs[k], &l.shaped.text[cl[k].start as usize..cl[k].end as usize])).collect();
    cs.sort_by(|a, b| a.0.total_cmp(&b.0));
    let text: String = cs.iter().map(|c| c.1).filter(|t| !t.starts_with(|c| ('\u{202A}'..='\u{202E}').contains(&c))).collect();
    text.chars().map(|c| if ('א'..='ת').contains(&c) { (b'A' + (c as u32 - 'א' as u32) as u8) as char } else { c }).collect::<String>().trim().to_owned()
}

const LTR: (&str, bool) = ("\u{202A}", false);
const RTL: (&str, bool) = ("\u{202B}", false);
const LRO: (&str, bool) = ("\u{202D}", false);
const RLO: (&str, bool) = ("\u{202E}", false);
const END: (&str, bool) = ("\u{202C}", false);

#[test]
fn excessive_embeddings_preserve_the_outer_override() {
    let text = format!("{}{}ab{}cd", RLO.0.repeat(256), END.0.repeat(255), END.0);
    let layout = lay(false, &[(&text, false)], &CharProps::default());
    assert!(layout.shaped.clusters.iter().all(|c| c.level <= 126));
    assert_eq!(seen(false, &[(&text, false)]), "bacd");
}

#[test]
fn runs_in_a_scope_go_in_its_direction() {
    let (a, d) = (("אבג ", true), ("(דהו).", true));
    for bidi in [false, true] {
        assert_eq!(seen(bidi, &[LTR, a, ("abc ", false), d, END]), "CBA abc (FED).");
        assert_eq!(seen(bidi, &[RTL, a, ("abc ", false), d, END]), ".)FED( abc CBA");
        assert_eq!(seen(bidi, &[LRO, a, ("abc ", false), d, END]), "ABC abc (DEF).");
        assert_eq!(seen(bidi, &[RLO, a, ("abc ", false), d, END]), ".)FED( cba CBA");
        // What isn't letters in a left-to-right run stays as it is.
        assert_eq!(seen(bidi, &[RTL, ("abc.;: ", false), ("אבג", true), END]), "CBA.;: abc");
        assert_eq!(seen(bidi, &[RTL, ("abc.;: ", true), ("אבג", true), END]), "CBA :;.abc");
    }
}

#[test]
fn a_scope_ends_before_a_left_to_right_run_only() {
    let (a, d) = (("אבג. ", true), ("דהו! ", true));
    let z = ("zz. ", false);
    assert_eq!(seen(false, &[LTR, a, END, d, z, d]), "CBA. FED! zz. FED!");
    assert_eq!(seen(false, &[LTR, a, END, z, d]), "CBA. zz. !FED");
    assert_eq!(seen(true, &[LTR, a, END, z, d]), "!FED. CBA. zz");
    // A tab ends it too.
    assert_eq!(seen(false, &[LTR, a, ("\t", false), d, z]), "CBA. \t !FEDzz.");
    // It ends with the left-to-right run it's in.
    assert_eq!(seen(true, &[("xy, ", false), LTR, d, z, END]), "zz.  !FEDxy,");
}

#[test]
fn runs_of_different_directions_keep_their_places() {
    assert_eq!(seen(true, &[("abc", false), ("12", true)]), "12abc");
    assert_eq!(seen(true, &[("abc", false), ("12", false)]), "abc12");
    assert_eq!(seen(false, &[("אבג", true), ("דהו", false)]), "CBAFED");
    // Signs are part of the numbers after a letter.
    assert_eq!(seen(true, &[("5% אבג", true)]), "CBA %5");
    assert_eq!(seen(true, &[("אבג 5% $7", true)]), "$7 5% CBA");
}

#[test]
fn right_to_left_runs_take_the_complex_script_font_but_for_numbers() {
    let props = CharProps { fonts: Fonts { cs: Some(FontRef::Name("Caladea".into())), ..Fonts::default() }, size: Some(40), cs_size: Some(30), ..Default::default() };
    let fonts = |rtl| {
        let l = lay(true, &[("ב 1.5% 23 a2", rtl)], &props);
        let cl = &l.shaped.clusters;
        cl.iter().map(|c| &l.shaped.styles[c.style as usize]).map(|s| (if s.family == "Caladea" { 'c' } else { 'l' }, s.size)).unzip::<_, _, String, Vec<f32>>()
    };
    let (of, sizes) = fonts(true);
    assert_eq!(of, "ccllllcllccc");
    assert!(sizes.iter().all(|&s| s == 15.0));
    let (of, sizes) = fonts(false);
    assert_eq!(of, "llllllllllll");
    assert!(sizes.iter().all(|&s| s == 20.0));
}

#[test]
fn signs_beside_numbers_after_arabic_letters_are_in_the_complex_script_font() {
    let props = CharProps { fonts: Fonts { cs: Some(FontRef::Name("Caladea".into())), ..Fonts::default() }, ..Default::default() };
    for (text, expected) in [("ב 5% #6", "ccllcll"), ("ب 5% #6", "lcccl")] {
        let l = lay(true, &[(text, true)], &props);
        let of: String = l.shaped.clusters.iter().map(|c| if l.shaped.styles[c.style as usize].family == "Caladea" { 'c' } else { 'l' }).collect();
        // (The Arabic letter's own font is another.)
        assert_eq!(of[of.len() - expected.len()..], *expected, "{text}");
    }
}
