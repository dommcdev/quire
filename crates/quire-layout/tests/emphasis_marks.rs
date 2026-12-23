//! Emphasis marks (`w:em`): what they take of a line's height, and where they go. Measured in Word.
use std::sync::Arc;

use quire_layout::{Engine, Item, ParaPlace, emphasis_marks};
use quire_model::*;

type Part = (&'static str, Emphasis, u16);

fn place(runs: &[Part], line: LineSpacing) -> ParaPlace {
    let props = |(_, em, size): &Part| Arc::new(CharProps { fonts: Fonts::all("Calibri"), size: Some(*size), emphasis: Some(*em), ..Default::default() });
    let mut p = Paragraph::new(runs[0].0, props(&runs[0]));
    for r in &runs[1..] {
        p.text.push_str(r.0);
        p.runs.push(quire_model::Run { end: p.text.len() as u32, props: props(r) });
    }
    p.props = ParaProps { space_before: Some(0), space_after: Some(0), line: Some(line), ..Default::default() };
    let doc = Document { body: vec![Block::para(p)], ..Default::default() };
    let out = Engine::new().layout(&doc);
    out.pages[0].items.iter().find_map(|i| if let Item::Para(p) = i { Some(p.clone()) } else { None }).unwrap()
}

const SINGLE: LineSpacing = LineSpacing::Multiple(1.0);

/// The height and baseline of a line of 11 pt text with its marks, in heights of the same line
/// without any, single spaced.
fn line(em: Emphasis, spacing: LineSpacing) -> [f32; 2] {
    let l = place(&[("dog", em, 22)], spacing).layout.lines[0].clone();
    let single = place(&[("dog", Emphasis::None, 22)], SINGLE).layout.lines[0].height;
    [l.height / single, l.baseline / single]
}

#[track_caller]
fn near(a: [f32; 2], b: [f32; 2]) {
    assert!((a[0] - b[0]).abs() < 0.01 && (a[1] - b[1]).abs() < 0.01, "{a:?} is not {b:?}");
}

#[test]
fn marks_take_a_quarter_of_the_line_above_or_below() {
    let [_, base] = line(Emphasis::None, SINGLE);
    near(line(Emphasis::Dot, SINGLE), [1.25, base + 0.25]);
    near(line(Emphasis::Comma, SINGLE), [1.25, base + 0.25]);
    near(line(Emphasis::Circle, SINGLE), [1.25, base + 0.25]);
    near(line(Emphasis::UnderDot, SINGLE), [1.25, base]);
}

#[test]
fn line_spacing_with_the_room_for_marks_leaves_the_height_as_it_is() {
    let [_, base] = line(Emphasis::None, SINGLE);
    // 1.1 lines don't have it, so their extra tenth is added; 1.5 do.
    near(line(Emphasis::Dot, LineSpacing::Multiple(1.1)), [1.35, base + 0.25]);
    near(line(Emphasis::Dot, LineSpacing::Multiple(1.5)), [1.5, base + 0.25]);
    near(line(Emphasis::UnderDot, LineSpacing::Multiple(1.5)), [1.5, base]);
    assert_eq!(line(Emphasis::Dot, LineSpacing::Exact(300)), line(Emphasis::None, LineSpacing::Exact(300)));
}

#[test]
fn a_quarter_is_of_the_whole_line_however_small_the_marked_text() {
    let mixed = |em| place(&[("big", Emphasis::None, 48), ("dot", em, 16)], SINGLE).layout.lines[0].height;
    assert!((mixed(Emphasis::Dot) / mixed(Emphasis::None) - 1.25).abs() < 0.01);
}

#[test]
fn marks_are_centred_on_letters_and_spaces_have_none() {
    let marks = |em| {
        let l = place(&[("ab c", em, 40)], SINGLE).layout.clone();
        let mut out = Vec::new();
        for (m, k) in l.frags.iter().flat_map(|f| emphasis_marks(&l, f)).zip([0, 1, 3]) {
            let ends = |i: usize| m.points.iter().map(|p| p[i]).fold([f32::MAX, f32::MIN], |a, v| [a[0].min(v), a[1].max(v)]);
            let mid = |i: usize| (ends(i)[0] + ends(i)[1]) / 2.0;
            assert!((mid(0) - l.xs[k] - l.advs[k] / 2.0).abs() < 0.05);
            out.push((mid(1), m.stroke.is_some()));
        }
        out
    };
    let dots = marks(Emphasis::Dot);
    assert!(dots.len() == 3 && dots.iter().all(|(y, ring)| *y < -20.0 && !ring), "{dots:?}");
    assert!(marks(Emphasis::UnderDot).iter().all(|(y, _)| *y > 4.0));
    assert!(marks(Emphasis::Circle).iter().all(|(_, ring)| *ring));
    assert!(marks(Emphasis::None).is_empty());
}
