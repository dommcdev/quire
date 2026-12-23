//! Glows, blurred shadows and reflections of letters (`w14:glow`, `w14:shadow`,
//! `w14:reflection`): the room lines have for them, and where they're drawn. Measured in Word.
use std::sync::Arc;

use quire_layout::{Engine, Item, ParaPlace, soft_copies};
use quire_model::*;

fn place(text: &str, props: CharProps, size: u16) -> ParaPlace {
    let props = Arc::new(CharProps { fonts: Fonts::all("Calibri"), size: Some(size * 2), ..props });
    let mut p = Paragraph::new(text, props.clone());
    p.mark = props;
    p.props = ParaProps { space_before: Some(0), space_after: Some(0), line: Some(LineSpacing::Multiple(1.0)), ..Default::default() };
    let doc = Document { body: vec![Block::para(p)], ..Default::default() };
    let out = Engine::new().layout(&doc);
    out.pages[0].items.iter().find_map(|i| if let Item::Para(p) = i { Some(p.clone()) } else { None }).unwrap()
}

/// What effects add to the line above and below.
#[track_caller]
fn adds(props: CharProps, size: u16, up: f32, down: f32) {
    let line = |props| {
        let l = place("Hxg", props, size).layout.lines[0].clone();
        [l.baseline, l.height - l.baseline]
    };
    let (with, without) = (line(props), line(CharProps::default()));
    let got = [with[0] - without[0], with[1] - without[1]];
    assert!((got[0] - up).abs() < 0.15 && (got[1] - down).abs() < 0.15, "{got:?} is not {:?}", [up, down]);
}

fn glow(radius: f32) -> CharProps {
    CharProps { text_glow: Some(TextGlow { radius, color: 0xFF0000FF }), ..Default::default() }
}

fn shadow(s: ShapeShadow) -> CharProps {
    CharProps { text_cast: Some(s.into()), ..Default::default() }
}

fn reflection(dist: f32, end: [f32; 2]) -> CharProps {
    CharProps { text_reflection: Some(TextReflection { blur: 0.0, dist, start: [0.5, 0.0], end, sy: -1.0 }), ..Default::default() }
}

#[test]
fn glows_take_three_quarters_of_their_radius() {
    adds(glow(40.0), 72, 30.0, 30.0);
    adds(glow(40.0), 24, 13.9, 13.9);
    adds(glow(18.0), 11, 3.7, 3.7);
}

#[test]
fn shadows_take_what_shows_of_them() {
    let s = ShapeShadow::new(0.0, 0.0, 0xFF0000FF);
    adds(shadow(ShapeShadow { blur: 15.0, ..s }), 24, 7.0, 7.0);
    adds(shadow(ShapeShadow { dy: -15.0, blur: 15.0, ..s }), 24, 13.9, 0.0);
    adds(shadow(ShapeShadow { dy: 10.0, ..s }), 24, 0.0, 4.6);
    // Upside down from the bottom of the line.
    adds(shadow(ShapeShadow { sy: -0.3, blur: 5.0, ax: 0.0, ay: 1.0, ..s }), 24, 0.0, 11.1);
}

#[test]
fn an_empty_paragraph_has_room_for_its_marks_glow() {
    let height = |p| place("", p, 24).layout.lines[0].height;
    assert!((height(glow(18.0)) - height(CharProps::default()) - 12.5).abs() < 0.2);
}

#[test]
fn reflections_go_as_far_as_they_can_be_seen() {
    adds(reflection(0.0, [0.0, 0.5]), 36, 0.0, 7.5);
    adds(reflection(0.0, [0.0, 1.0]), 36, 0.0, 24.6);
    // Still there at its end, it goes on.
    adds(reflection(0.0, [1.0, 0.5]), 36, 0.0, 24.6);
    adds(reflection(10.0, [0.0, 1.0]), 36, 0.0, 50.1);
}

#[test]
fn copies_are_drawn_around_and_under_the_letters() {
    let mask = |props| {
        let p = place("H H", props, 72);
        let copies: Vec<_> = p.layout.frags.iter().flat_map(|f| soft_copies(&p.layout, f)).collect();
        assert_eq!(copies.len(), 1);
        copies[0].mask().unwrap()
    };
    let g = mask(glow(18.0));
    // Half gone at half its radius left of the letter, whose stem starts some 7 points in.
    let row = ((-20.0 - g.rect[1]) / g.rect[3] * g.rows as f32) as usize * g.cols;
    let at = g.alpha[row..row + g.cols].iter().position(|&a| a > 127).unwrap() as f32 / g.cols as f32 * g.rect[2] + g.rect[0];
    assert!((-5.5..-1.0).contains(&at), "{at}");
    let r = mask(reflection(0.0, [0.0, 0.5]));
    let bottom = r.alpha.iter().rposition(|&a| a > 8).unwrap() / r.cols;
    let bottom = bottom as f32 / r.rows as f32 * r.rect[3] + r.rect[1];
    assert!(r.rect[1] > -3.0 && (28.0..36.0).contains(&bottom), "{bottom}");
    // A plain shadow is a sharp copy of the glyphs instead.
    let p = place("H", shadow(ShapeShadow::new(10.0, 0.0, 0xFF000080)), 36);
    let sharp = p.layout.shaped.styles[p.layout.frags[0].style as usize].fx.shadow.unwrap();
    assert!((sharp.dx - 6.16).abs() < 0.01 && soft_copies(&p.layout, &p.layout.frags[0]).is_empty());
}
