//! Lines with letters past Latin-1 in "Times New Roman CYR", "Arial CYR" or "Courier New CYR", other
//! names Windows has for fonts, make room for Calibri, and that room is all after the paragraph's
//! last line. Measured in Word at 24 points.
use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

/// The baselines' distances and what the paragraph has after its last line's own height.
fn room(font: &str, text: &str, line: LineSpacing) -> (Vec<f32>, f32) {
    let run = CharProps { fonts: Fonts::all(font), size: Some(48), ..Default::default() };
    let mut p = Paragraph::new(text, Arc::new(run));
    p.props.line = Some(line);
    p.props.space_after = Some(0);
    let l = Engine::new().layout(&Document { body: vec![Block::para(p)], ..Default::default() });
    let Item::Para(p) = &l.pages[0].items[0] else { panic!() };
    let lines = &p.layout.lines;
    let steps: Vec<f32> = lines.windows(2).map(|l| l[1].top + l[1].baseline - l[0].top - l[0].baseline).collect();
    (steps, lines[lines.len() - 1].height - lines[0].height)
}

#[test]
fn cyrillic_names_have_their_room_after_the_paragraph() {
    let single = LineSpacing::Multiple(1.0);
    let check = |font: &str, text: &str, line, step: f32, more: f32| {
        let (steps, extra) = room(font, text, line);
        assert!(steps.iter().all(|s| (s - step).abs() < 0.1), "{font} {text}: {steps:?}");
        assert!((extra - more).abs() < 0.15, "{font} {text}: {extra}");
    };
    // The first of the lines is plain, so the last one's height tells the room of the others.
    check("Times New Roman CYR", "End\nцены\nдля", single, 27.6, 3.4);
    check("Times New Roman CYR", "End\nцены\nEnd", single, 27.6, 1.7);
    check("Times New Roman CYR", "End\nł\nEnd", single, 27.6, 1.7);
    check("Times New Roman CYR", "End\né – ’\nEnd", single, 27.6, 0.0);
    check("Arial CYR", "End\nцены\nдля", single, 27.6, 3.4);
    check("Courier New CYR", "End\nцены", single, 27.2, 2.9);
    check("Times New Roman CYR", "End\nцены", LineSpacing::Multiple(2.0), 55.2, 3.4);
    check("Times New Roman CYR", "End\nцены", LineSpacing::Exact(600), 30.0, 0.0);
    check("Times New Roman CYR", "End\nцены", LineSpacing::AtLeast(700), 35.0, 0.0);
    check("Times New Roman", "End\nцены\nдля", single, 27.6, 0.0);
    check("Times New Roman CE", "End\nцены\nдля", single, 27.6, 0.0);
}
