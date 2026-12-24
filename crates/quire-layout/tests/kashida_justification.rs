//! Lines justified by lengthening Arabic letters' joins (`lowKashida` and the like). Measured in Word.
use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

/// The first line of `text` in a column it leaves `free` points of: how far each letter is moved away
/// from the one before it, or a space widened, as (byte, points).
fn stretched(text: &str, mode: u32, free: f32) -> Vec<(usize, f32)> {
    let lay = |align, right| {
        let mut p = Paragraph::new(&format!("{text}{LINE_BREAK}ا"), Arc::default());
        p.props = ParaProps { align: Some(align), bidi: Some(true), indent_right: Some(right), ..Default::default() };
        let chars = CharProps { rtl: Some(true), fonts: Fonts::all("Arial"), size: Some(20), cs_size: Some(20), ..Default::default() };
        for r in &mut p.runs {
            r.props = Arc::new(chars.clone());
        }
        let mut d = Document::default();
        d.body = vec![Block::para(p)];
        Arc::make_mut(&mut d.settings).compat_mode = mode as _;
        let l = Engine::new().layout(&d);
        let Item::Para(p) = &l.pages[0].items[0] else { panic!() };
        p.layout.clone()
    };
    let l = lay(Align::Left, 0);
    let width = l.lines[0].right - l.lines[0].left;
    let l = lay(Align::LowKashida, ((468.0 - width - free) * 20.0) as i32);
    let end = l.lines[0].clusters.end as usize;
    (0..end).map(|k| (l.shaped.clusters[k].start as usize, l.advs[k] - l.shaped.clusters[k].adv)).filter(|c| c.1 > 0.05).collect()
}

fn check(text: &str, mode: u32, free: f32, expected: &[(char, f32)]) {
    let got = stretched(text, mode, free);
    let same = got.len() == expected.len() && got.iter().zip(expected).all(|(g, e)| text[g.0..].starts_with(e.0) && (g.1 - e.1).abs() < 0.1);
    let got: Vec<_> = got.iter().map(|g| (text[g.0..].chars().next().unwrap(), g.1)).collect();
    assert!(same, "{text} {mode} {free}: {got:?}, not {expected:?}");
}

#[test]
fn joins_after_seen_are_lengthened_first() {
    // A tatweel is 2.085pt wide: four of them, then two before a final dal with half a space, then
    // two at the others, then all alike.
    let text = "قسم يد في";
    check(text, 15, 4.0, &[('م', 4.0)]);
    check(text, 15, 8.34 + 2.78, &[('م', 8.34), (' ', 0.56), ('د', 1.67), (' ', 0.56)]);
    check(text, 15, 8.34 + 4.17 + 2.78 + 6.0, &[('س', 2.0), ('م', 8.34 + 2.0), (' ', 1.39), ('د', 4.17), (' ', 1.39), ('ي', 2.0)]);
}

#[test]
fn lam_and_alef_are_not_parted() {
    check("سلا لا", 15, 4.0, &[('ل', 4.0)]);
    check("بلا لا", 12, 4.0, &[('ل', 4.0)]);
}

#[test]
fn before_word_2013_the_last_words_have_a_tatweel_each() {
    let text = "قسم يد في";
    check(text, 14, 2.5, &[(' ', 0.21), (' ', 0.21), ('ي', 2.085)]);
    check(text, 14, 4.2, &[('د', 2.085), ('ي', 2.085)]);
    // All of them, however far.
    check(text, 14, 12.0, &[('م', 4.0), ('د', 4.0), ('ي', 4.0)]);
    // One a word: before a final beh rather than a final reh, and before a beh rather than the last one.
    check("بابر", 14, 3.0, &[('ا', 3.0)]);
    check("ببمن", 14, 3.0, &[('ب', 3.0)]);
}
