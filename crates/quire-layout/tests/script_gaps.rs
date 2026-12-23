//! The room between East Asian letters and Western ones or digits (`w:autoSpaceDE`,
//! `w:autoSpaceDN`), measured in Word.
use std::sync::Arc;

use quire_layout::{Engine, Item, ParaLayout};
use quire_model::*;

fn layout(text: &str, props: ParaProps, chars: CharProps) -> Arc<ParaLayout> {
    let chars = CharProps { fonts: Fonts::all("Arial"), size: Some(40), ..chars };
    let mut p = Paragraph::new(text, Arc::new(chars));
    p.props = props;
    let doc = Document { body: vec![Block::para(p)], ..Default::default() };
    let out = Engine::new().layout(&doc);
    out.pages[0].items.iter().find_map(|i| if let Item::Para(p) = i { Some(p.layout.clone()) } else { None }).unwrap()
}

/// The room before each character, in ems.
fn gaps(l: &ParaLayout) -> Vec<f32> {
    (1..l.xs.len()).map(|k| (l.xs[k] - l.xs[k - 1] - l.advs[k - 1]) / 20.0).map(|g| (g * 100.0).round() / 100.0).collect()
}

#[test]
fn letters_and_digits_stand_apart_from_east_asian_ones() {
    // A quarter of an em before, half the average width of Arial's characters after.
    let of = |t: &str| gaps(&layout(t, ParaProps::default(), CharProps::default()));
    for t in ["漢A漢", "漢1漢", "あéあ", "ア1ア", "가Я가"] {
        let g = of(t);
        assert!(g[0] == 0.25 && (0.2..0.24).contains(&g[1]), "{t}: {g:?}");
    }
    for t in ["漢.漢", "漢(漢", "。A。", "ーAー", "①A①", "〇1〇", "漢 A", "AA1", "漢漢字"] {
        assert_eq!(of(t), [0.0, 0.0], "{t}");
    }
}

#[test]
fn paragraphs_can_turn_it_off() {
    let of = |de, dn| gaps(&layout("漢A漢1", ParaProps { auto_space_de: Some(de), auto_space_dn: Some(dn), ..Default::default() }, CharProps::default())).iter().map(|g| *g > 0.0).collect::<Vec<_>>();
    assert_eq!(of(false, true), [false, false, true]);
    assert_eq!(of(true, false), [true, true, false]);
}

#[test]
fn letter_spacing_adds_a_quarter_of_itself() {
    let l = layout("漢A", ParaProps::default(), CharProps { spacing: Some(80), ..Default::default() });
    assert!((l.xs[1] - l.xs[0] - l.advs[0] - 6.0).abs() < 0.05);
}

#[test]
fn it_stretches_in_justified_lines_and_not_at_their_start() {
    let l = layout(&"漢字A漢1".repeat(12), ParaProps { align: Some(Align::Justify), ..Default::default() }, CharProps::default());
    assert!(l.lines.len() > 1);
    let first = &l.lines[0];
    assert!((first.right - l.width).abs() < 0.1);
    assert_eq!(l.xs[l.lines[1].clusters.start as usize], 0.0);
    // Only the gaps have the room, all of them the same.
    let g = gaps(&l);
    assert!(g[0] == 0.0 && g[1] > 0.25 && (g[1] - g[6]).abs() < 0.011, "{g:?}");
}
